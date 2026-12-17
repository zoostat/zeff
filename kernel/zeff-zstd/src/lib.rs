//! The zstd calls of the Arrow and Parquet crates, answered in pure Rust.
//!
//! Both crates reach zstd through the crate `zstd`, which binds the reference C code. The engine
//! links no C on a path that bears a result (Engine and Project Specification, section 8.3,
//! point 3), and the C code does not build for the browser. This crate has that crate's name
//! and the few items the two crates call, and answers them with `ruzstd`. The workspace's
//! `[patch]` puts it in the other's place, so the two crates are built unchanged.
//!
//! Unpacking is the whole of the format. Packing is `ruzstd`'s one level, its fastest, whatever
//! level is asked for: a frame any zstd reader unpacks, and the same bytes on every target.

/// The levels a caller may ask for. Every one of them is taken and packs the same way, so the
/// range is the widest the format's own tools take.
pub fn compression_level_range() -> std::ops::RangeInclusive<i32> {
    -131_072..=22
}

/// One buffer packed or unpacked in one call, as the two crates use zstd.
pub mod bulk {
    use crate::zstd_safe::WriteBuf;
    use ruzstd::decoding::FrameDecoder;
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    use std::io;
    use std::marker::PhantomData;

    /// The answer of a build that leaves zstd out (the feature `apart`).
    fn not_in_this_build() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "zstd is not in this build of the engine",
        )
    }

    /// Packs buffers. The level is taken and not used: there is one.
    #[derive(Debug)]
    pub struct Compressor<'a> {
        of_the_interface: PhantomData<&'a ()>,
    }

    impl Compressor<'static> {
        /// A packer. It cannot fail, and answers as the interface asks.
        pub fn new(_level: i32) -> io::Result<Self> {
            Ok(Self {
                of_the_interface: PhantomData,
            })
        }
    }

    impl Compressor<'_> {
        /// Packs `source` as one frame into `destination`, from where it stands, and says how
        /// many bytes were written. The buffer ends with the frame.
        pub fn compress_to_buffer<C: WriteBuf + ?Sized>(
            &mut self,
            source: &[u8],
            destination: &mut C,
        ) -> io::Result<usize> {
            if cfg!(feature = "apart") {
                return Err(not_in_this_build());
            }
            let frame = compress_to_vec(source, CompressionLevel::Fastest);
            let (bytes, start) = destination.target();
            if start > bytes.len() {
                return Err(io::Error::other("the buffer ends before its own position"));
            }
            bytes.truncate(start);
            bytes.extend_from_slice(&frame);
            destination.wrote(frame.len());
            Ok(frame.len())
        }
    }

    /// Unpacks buffers.
    pub struct Decompressor<'a> {
        decoder: FrameDecoder,
        of_the_interface: PhantomData<&'a ()>,
    }

    impl std::fmt::Debug for Decompressor<'_> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Decompressor")
        }
    }

    impl Decompressor<'static> {
        /// An unpacker. It cannot fail, and answers as the interface asks.
        pub fn new() -> io::Result<Self> {
            Ok(Self {
                decoder: FrameDecoder::new(),
                of_the_interface: PhantomData,
            })
        }
    }

    impl Decompressor<'_> {
        /// Unpacks the frames of `source` into the room `destination` has from where it stands,
        /// and says how many bytes were written. The buffer is never grown: frames that hold
        /// more than the room there is are an error, so a file cannot make the engine take
        /// more memory than the file's own page said.
        pub fn decompress_to_buffer<C: WriteBuf + ?Sized>(
            &mut self,
            source: &[u8],
            destination: &mut C,
        ) -> io::Result<usize> {
            if cfg!(feature = "apart") {
                return Err(not_in_this_build());
            }
            let (bytes, start) = destination.target();
            if start > bytes.len() {
                return Err(io::Error::other("the buffer ends before its own position"));
            }
            bytes.truncate(start);
            self.decoder
                .decode_all_to_vec(source, bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("zstd: {e}")))?;
            let written = bytes.len() - start;
            destination.wrote(written);
            Ok(written)
        }

        /// Unpacks the frames of `data` into a new buffer of at most `capacity` bytes.
        pub fn decompress(&mut self, data: &[u8], capacity: usize) -> io::Result<Vec<u8>> {
            let mut bytes = Vec::with_capacity(capacity);
            self.decompress_to_buffer(data, &mut bytes)?;
            Ok(bytes)
        }
    }
}

/// The two sizes the Arrow and Parquet crates ask of zstd, and the buffers they hand it.
pub mod zstd_safe {
    use std::io::Cursor;

    /// A frame begins with these four bytes.
    const MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

    /// A buffer the bulk calls write into: a vector, or a cursor that stands somewhere in one.
    pub trait WriteBuf {
        /// The bytes behind the buffer, and where in them the writing starts.
        fn target(&mut self) -> (&mut Vec<u8>, usize);
        /// Told how many bytes were written, to move on by them.
        fn wrote(&mut self, _count: usize) {}
    }

    impl WriteBuf for Vec<u8> {
        fn target(&mut self) -> (&mut Vec<u8>, usize) {
            (self, 0)
        }
    }

    impl<W: WriteBuf + ?Sized> WriteBuf for &mut W {
        fn target(&mut self) -> (&mut Vec<u8>, usize) {
            (**self).target()
        }

        fn wrote(&mut self, count: usize) {
            (**self).wrote(count);
        }
    }

    impl<W: WriteBuf> WriteBuf for Cursor<W> {
        fn target(&mut self) -> (&mut Vec<u8>, usize) {
            let at = usize::try_from(self.position()).unwrap_or(usize::MAX);
            let (bytes, start) = self.get_mut().target();
            (bytes, start.saturating_add(at))
        }

        fn wrote(&mut self, count: usize) {
            self.set_position(self.position().saturating_add(count as u64));
        }
    }

    /// Room enough for `len` bytes packed, whatever they are. Callers reserve by it and no
    /// more: the packer grows the buffer itself.
    pub fn compress_bound(len: usize) -> usize {
        len.saturating_add(len >> 7).saturating_add(64)
    }

    /// The bytes are not the beginning of a frame, or stop inside its header.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ContentSizeError;

    impl std::fmt::Display for ContentSizeError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("not the beginning of a zstd frame")
        }
    }

    impl std::error::Error for ContentSizeError {}

    /// How many bytes the first frame of `source` holds unpacked, where its header says, and
    /// `None` where the header leaves it out.
    pub fn get_frame_content_size(source: &[u8]) -> Result<Option<u64>, ContentSizeError> {
        let rest = source.strip_prefix(&MAGIC).ok_or(ContentSizeError)?;
        let (&descriptor, rest) = rest.split_first().ok_or(ContentSizeError)?;
        let single_segment = descriptor & 0b0010_0000 != 0;
        let dictionary_id = match descriptor & 0b11 {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        let window = usize::from(!single_segment);
        let field = rest.get(window + dictionary_id..).ok_or(ContentSizeError)?;
        let number = |width: usize| -> Result<u64, ContentSizeError> {
            let bytes = field.get(..width).ok_or(ContentSizeError)?;
            let mut eight = [0u8; 8];
            eight[..width].copy_from_slice(bytes);
            Ok(u64::from_le_bytes(eight))
        };
        match descriptor >> 6 {
            0 if single_segment => number(1).map(Some),
            0 => Ok(None),
            // Two bytes hold the size less 256.
            1 => number(2).map(|size| Some(size + 256)),
            2 => number(4).map(Some),
            _ => number(8).map(Some),
        }
    }
}

#[cfg(all(test, not(feature = "apart")))]
mod tests {
    use super::bulk::{Compressor, Decompressor};
    use super::zstd_safe::{compress_bound, get_frame_content_size};
    use std::io::Cursor;

    /// Bytes with runs and repeats, and some that do not pack.
    fn sample(len: usize) -> Vec<u8> {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        (0..len)
            .map(|i| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                if i % 97 < 60 {
                    (i / 97 % 251) as u8
                } else {
                    (state >> 32) as u8
                }
            })
            .collect()
    }

    #[test]
    fn what_is_packed_unpacks_to_itself_at_every_size() {
        for len in [
            0, 1, 2, 255, 256, 257, 4096, 131_071, 131_072, 131_073, 1_000_000,
        ] {
            let plain = sample(len);
            let mut packed = Vec::new();
            let written = Compressor::new(3)
                .unwrap()
                .compress_to_buffer(&plain, &mut packed)
                .unwrap();
            assert_eq!(written, packed.len(), "{len}");
            let back = Decompressor::new()
                .unwrap()
                .decompress(&packed, plain.len())
                .unwrap();
            assert_eq!(back, plain, "{len}");
        }
    }

    #[test]
    fn a_cursor_is_written_from_where_it_stands_and_the_bytes_before_it_are_kept() {
        let plain = sample(5000);
        let mut packed = b"head".to_vec();
        packed.reserve(compress_bound(plain.len()));
        let mut cursor = Cursor::new(&mut packed);
        cursor.set_position(4);
        let written = Compressor::new(1)
            .unwrap()
            .compress_to_buffer(&plain, &mut cursor)
            .unwrap();
        assert_eq!(cursor.position(), 4 + written as u64);
        assert_eq!(&packed[..4], b"head");
        assert_eq!(packed.len(), 4 + written);

        let mut back = b"before".to_vec();
        back.reserve(plain.len());
        let mut cursor = Cursor::new(&mut back);
        cursor.set_position(6);
        let count = Decompressor::new()
            .unwrap()
            .decompress_to_buffer(&packed[4..], &mut cursor)
            .unwrap();
        assert_eq!(count, plain.len());
        assert_eq!(&back[..6], b"before");
        assert_eq!(&back[6..], &plain[..]);
    }

    #[test]
    fn frames_that_hold_more_than_the_room_are_refused_and_the_buffer_is_left_as_it_was() {
        let plain = sample(10_000);
        let mut packed = Vec::new();
        Compressor::new(3)
            .unwrap()
            .compress_to_buffer(&plain, &mut packed)
            .unwrap();
        let mut small = b"kept".to_vec();
        small.reserve_exact(100);
        let room = small.capacity();
        let mut cursor = Cursor::new(&mut small);
        cursor.set_position(4);
        let refused = Decompressor::new()
            .unwrap()
            .decompress_to_buffer(&packed, &mut cursor);
        assert!(refused.is_err());
        assert_eq!(small, b"kept");
        assert_eq!(small.capacity(), room);
    }

    #[test]
    fn bytes_that_are_no_frame_are_an_error_and_never_a_panic() {
        let mut unpacker = Decompressor::new().unwrap();
        for bytes in [
            &b""[..],
            b"PAR1",
            b"\x28\xB5\x2F\xFD",
            b"\x28\xB5\x2F\xFD\xFF\xFF\xFF",
        ] {
            let answer = unpacker.decompress(bytes, 64);
            assert!(answer.is_err() || answer.unwrap().is_empty(), "{bytes:?}");
        }
        let plain = sample(3000);
        let mut packed = Vec::new();
        Compressor::new(3)
            .unwrap()
            .compress_to_buffer(&plain, &mut packed)
            .unwrap();
        for cut in 0..packed.len() {
            let answer = unpacker.decompress(&packed[..cut], plain.len());
            assert!(answer.is_err() || answer.unwrap() != plain, "cut at {cut}");
        }
    }

    #[test]
    fn the_size_in_a_frame_header_is_read_in_each_of_its_widths() {
        let head = |descriptor: u8, rest: &[u8]| {
            let mut bytes = vec![0x28, 0xB5, 0x2F, 0xFD, descriptor];
            bytes.extend_from_slice(rest);
            bytes
        };
        // One segment and the size in one byte.
        assert_eq!(
            get_frame_content_size(&head(0b0010_0000, &[200])),
            Ok(Some(200))
        );
        // No size at all: a window byte follows and nothing else.
        assert_eq!(
            get_frame_content_size(&head(0b0000_0000, &[0x58])),
            Ok(None)
        );
        // Two bytes, after the window byte, hold the size less 256.
        assert_eq!(
            get_frame_content_size(&head(0b0100_0000, &[0x58, 0x01, 0x00])),
            Ok(Some(257))
        );
        // Four bytes, after a window byte and a dictionary number of two bytes.
        assert_eq!(
            get_frame_content_size(&head(0b1000_0010, &[0x58, 9, 9, 0x40, 0x42, 0x0F, 0x00])),
            Ok(Some(1_000_000))
        );
        // Eight bytes in one segment.
        assert_eq!(
            get_frame_content_size(&head(0b1110_0000, &[0, 0, 0, 0, 1, 0, 0, 0])),
            Ok(Some(1 << 32))
        );
        assert!(get_frame_content_size(b"PAR1....").is_err());
        assert!(get_frame_content_size(&head(0b1000_0000, &[0x58, 1])).is_err());
        assert!(get_frame_content_size(&[0x28, 0xB5, 0x2F, 0xFD]).is_err());
    }
}

#[cfg(all(test, feature = "apart"))]
mod apart {
    use super::bulk::{Compressor, Decompressor};

    #[test]
    fn a_build_that_leaves_zstd_out_says_so_by_name() {
        let mut packed = Vec::new();
        let refused = Compressor::new(3)
            .unwrap()
            .compress_to_buffer(b"some bytes", &mut packed)
            .unwrap_err();
        assert!(refused.to_string().contains("zstd"));
        assert!(packed.is_empty());
        let refused = Decompressor::new()
            .unwrap()
            .decompress(&[0x28, 0xB5, 0x2F, 0xFD, 0x20, 0x00], 16)
            .unwrap_err();
        assert!(refused.to_string().contains("zstd"));
    }
}
