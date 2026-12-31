//! A walk over the footer and the page heads of a Parquet file, before the Parquet crate
//! reads them (release 0.12.0, step 7a).
//!
//! A Parquet file writes its footer and the head of each page in Thrift's compact form: a
//! struct is a run of fields, each a byte of kind and place and then its value, and a list
//! begins with the number of its items. The Parquet crate makes room for as many items, or
//! as many bytes of a text, as the file says before it reads one. A damaged number there
//! asks for more memory than the file could fill, and where the machine has not got it the
//! program ends where it stands, a stop that cannot be caught.
//!
//! The walk here follows the same form with the crate's own rules and makes room for
//! nothing. Each item of a list takes a byte or more, so a list that says it holds more
//! items than there are bytes left is damaged, and so is a text longer than the bytes left.
//! Whatever else the walk cannot follow is left to the crate, which refuses it in its own
//! words.

/// Why a walk ended before the end of what it walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// A list, a map or a text says it holds more than the bytes left can be.
    Vast,
    /// The bytes are not the compact form, or end inside it. The Parquet crate refuses them.
    Unreadable,
}

/// The kinds of value the compact form has, as the byte of a field or of a list names them.
mod kind {
    pub(super) const TRUE: u8 = 1;
    pub(super) const FALSE: u8 = 2;
    pub(super) const BYTE: u8 = 3;
    pub(super) const I16: u8 = 4;
    pub(super) const I32: u8 = 5;
    pub(super) const I64: u8 = 6;
    pub(super) const DOUBLE: u8 = 7;
    pub(super) const BINARY: u8 = 8;
    pub(super) const LIST: u8 = 9;
    pub(super) const SET: u8 = 10;
    pub(super) const MAP: u8 = 11;
    pub(super) const STRUCT: u8 = 12;
    pub(super) const UUID: u8 = 13;
}

/// How deep a value that is passed over may lie inside others. The Parquet crate passes over
/// to the same depth.
const DEEPEST: u8 = 64;

struct Walk<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Walk<'_> {
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn byte(&mut self) -> Result<u8, Stop> {
        let byte = *self.bytes.get(self.at).ok_or(Stop::Unreadable)?;
        self.at += 1;
        Ok(byte)
    }

    fn skip(&mut self, bytes: usize) -> Result<(), Stop> {
        if bytes > self.left() {
            return Err(Stop::Unreadable);
        }
        self.at += bytes;
        Ok(())
    }

    /// A whole number of varying length, read as the Parquet crate reads one.
    fn number(&mut self) -> Result<u64, Stop> {
        let mut value: u64 = 0;
        let mut shift: u32 = 0;
        loop {
            let byte = self.byte()?;
            value |= u64::from(byte & 0x7f).wrapping_shl(shift);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
            shift = shift.wrapping_add(7);
        }
    }

    /// A signed number: the sign is folded into the lowest bit.
    fn signed(&mut self) -> Result<i64, Stop> {
        let value = self.number()?;
        Ok((value >> 1) as i64 ^ -((value & 1) as i64))
    }

    /// A number of 32 bits as the Parquet crate reads one where it knows the field: whatever
    /// kind the field says it is, and the low 32 bits of a number written longer.
    fn of_32_bits(&mut self) -> Result<i64, Stop> {
        Ok(i64::from(self.signed()? as i32))
    }

    /// A number of items, each of which takes a byte or more: more than the bytes left is
    /// damage.
    fn items(&self, said: u64) -> Result<usize, Stop> {
        match usize::try_from(said) {
            Ok(items) if items <= self.left() => Ok(items),
            _ => Err(Stop::Vast),
        }
    }

    /// The kind of the items of a list or of a map, from its four bits. A truth value among
    /// them takes no byte where the crate passes over it.
    fn of_items(four: u8) -> Result<u8, Stop> {
        match four {
            kind::TRUE | kind::FALSE => Ok(kind::TRUE),
            kind::BYTE..=kind::UUID => Ok(four),
            _ => Err(Stop::Unreadable),
        }
    }

    /// The next field of a struct that the crate reads field by field: its place and the
    /// kind it says it is, and `None` at the end of the struct. `last` is the place of the
    /// field before, from which a place is counted where it is not written whole.
    fn field(&mut self, last: i16) -> Result<Option<(i16, u8)>, Stop> {
        let head = self.byte()?;
        let of = head & 0x0f;
        if of == 0 {
            return Ok(None);
        }
        if of > kind::UUID {
            return Err(Stop::Unreadable);
        }
        let place = match head >> 4 {
            0 => self.signed()? as i16,
            step => last.checked_add(i16::from(step)).ok_or(Stop::Unreadable)?,
        };
        Ok(Some((place, of)))
    }

    /// A struct of which the crate reads the fields `known` takes, by their places alone,
    /// and passes over the rest by the kind each says it is. `known` reads the value of a
    /// field it takes and says so.
    fn fields(
        &mut self,
        mut known: impl FnMut(&mut Self, i16, u8) -> Result<bool, Stop>,
    ) -> Result<(), Stop> {
        let mut last = 0;
        while let Some((place, of)) = self.field(last)? {
            if !known(self, place, of)? {
                self.pass(of, DEEPEST)?;
            }
            last = place;
        }
        Ok(())
    }

    /// Passes over one value of the kind given, as the crate passes over a field it does
    /// not know.
    fn pass(&mut self, of: u8, depth: u8) -> Result<(), Stop> {
        if depth == 0 {
            return Err(Stop::Unreadable);
        }
        match of {
            kind::TRUE | kind::FALSE => Ok(()),
            kind::BYTE => self.skip(1),
            kind::I16 | kind::I32 | kind::I64 => self.number().map(|_| ()),
            kind::DOUBLE => self.skip(8),
            kind::BINARY => {
                let said = self.number()?;
                let length = self.items(said)?;
                self.skip(length)
            }
            kind::LIST | kind::SET => {
                let head = self.byte()?;
                // Some writers leave the kind out of an empty list.
                if head == 0 {
                    return Ok(());
                }
                let items_of = Self::of_items(head & 0x0f)?;
                let said = match head >> 4 {
                    15 => {
                        let said = self.number()?;
                        if said > i32::MAX as u64 {
                            return Err(Stop::Unreadable);
                        }
                        said
                    }
                    few => u64::from(few),
                };
                let items = self.items(said)?;
                if items_of == kind::TRUE {
                    return Ok(());
                }
                for _ in 0..items {
                    self.pass(items_of, depth - 1)?;
                }
                Ok(())
            }
            kind::MAP => {
                let said = self.number()?;
                if said > i32::MAX as u64 {
                    return Err(Stop::Unreadable);
                }
                if said == 0 {
                    return Ok(());
                }
                let kinds = self.byte()?;
                let key = Self::of_items(kinds >> 4)?;
                let value = Self::of_items(kinds & 0x0f)?;
                let items = self.items(said)?;
                if key == kind::TRUE && value == kind::TRUE {
                    return Ok(());
                }
                for _ in 0..items {
                    self.pass(key, depth - 1)?;
                    self.pass(value, depth - 1)?;
                }
                Ok(())
            }
            kind::STRUCT => loop {
                let head = self.byte()?;
                let of = head & 0x0f;
                if of == 0 {
                    return Ok(());
                }
                if of > kind::UUID {
                    return Err(Stop::Unreadable);
                }
                // A place written whole is a number of its own. A place counted from the
                // field before needs no reading.
                if head >> 4 == 0 {
                    self.number()?;
                }
                self.pass(of, depth - 1)?;
            },
            kind::UUID => self.skip(16),
            _ => Err(Stop::Unreadable),
        }
    }
}

/// Whether the footer of a Parquet file holds a list, a map or a text that says it is larger
/// than the bytes of the footer that follow it. `false` for a footer the walk cannot follow.
///
/// The footer is walked by the kind each field says it is. The Parquet crate reads the
/// fields it knows by their places alone, so the two part ways in a footer that writes a
/// known field as another kind than the format gives it, which no writer does.
pub(crate) fn footer_is_vast(footer: &[u8]) -> bool {
    let mut walk = Walk {
        bytes: footer,
        at: 0,
    };
    walk.pass(kind::STRUCT, DEEPEST) == Err(Stop::Vast)
}

/// What the head of a page says, as far as the room the page asks for goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageHead {
    /// The bytes the head itself takes.
    pub(crate) length: usize,
    /// The kind of page: 0 values, 1 an index, 2 a dictionary, 3 values of the second form.
    pub(crate) kind: i64,
    /// The bytes the page says it holds unpacked.
    pub(crate) unpacked: i64,
    /// The bytes the page takes in the file, after its head.
    pub(crate) packed: i64,
    /// For a page of the second form: the bytes of its levels, which are never packed, and
    /// whether the values after them are.
    pub(crate) second: Option<Second>,
}

/// The part of a page head that only the second form of a values page has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Second {
    pub(crate) definition: i64,
    pub(crate) repetition: i64,
    pub(crate) packed: bool,
}

/// The head of the page that begins `bytes`, which run to the end of the file, read as the
/// Parquet crate (60.0.0) reads it without the page's statistics. A head without its kind
/// or one of its two sizes, which the crate refuses, is unreadable.
///
/// The crate takes a field it knows by its place alone and reads it as what the format says
/// it is, whatever kind the file says: a size written as a truth value is still read as a
/// number from the bytes that follow, and the head of the second form written as a text is
/// still read as a struct. The walk does the same, so that the sizes it holds to the bound
/// are the sizes the crate will make room for. The sizes are numbers of 32 bits, and the low
/// 32 bits of a longer number are kept: a damaged head whose size was written as
/// -2,232,418,304 asked the crate for 2,062,548,992 bytes.
pub(crate) fn page_head(bytes: &[u8]) -> Result<PageHead, Stop> {
    let (mut kind, mut unpacked, mut packed, mut second) = (None, None, None, None);
    let mut walk = Walk { bytes, at: 0 };
    walk.fields(|walk, place, _| {
        match place {
            1 => kind = Some(walk.of_32_bits()?),
            2 => unpacked = Some(walk.of_32_bits()?),
            3 => packed = Some(walk.of_32_bits()?),
            // A sum of the page's bytes.
            4 => drop(walk.of_32_bits()?),
            // The head of a page of values: four numbers, and statistics passed over.
            5 => walk.fields(|walk, place, _| match place {
                1..=4 => walk.of_32_bits().map(|_| true),
                _ => Ok(false),
            })?,
            // The head of an index, which has no field.
            6 => walk.fields(|_, _, _| Ok(false))?,
            // The head of a dictionary: two numbers and whether it is sorted.
            7 => walk.fields(|walk, place, of| match place {
                1 | 2 => walk.of_32_bits().map(|_| true),
                3 => truth(of).map(|_| true),
                _ => Ok(false),
            })?,
            // The head of a page of values of the second form.
            8 => {
                let mut head = Second {
                    definition: 0,
                    repetition: 0,
                    // A page that does not say is packed.
                    packed: true,
                };
                walk.fields(|walk, place, of| {
                    match place {
                        1..=4 => drop(walk.of_32_bits()?),
                        5 => head.definition = walk.of_32_bits()?,
                        6 => head.repetition = walk.of_32_bits()?,
                        7 => head.packed = truth(of)?,
                        _ => return Ok(false),
                    }
                    Ok(true)
                })?;
                second = Some(head);
            }
            _ => return Ok(false),
        }
        Ok(true)
    })?;
    match (kind, unpacked, packed) {
        (Some(kind), Some(unpacked), Some(packed)) => Ok(PageHead {
            length: walk.at,
            kind,
            unpacked,
            packed,
            second,
        }),
        _ => Err(Stop::Unreadable),
    }
}

/// A truth value, which is the kind of its field and takes no byte. The crate refuses a
/// field of another kind in its place.
fn truth(of: u8) -> Result<bool, Stop> {
    match of {
        kind::TRUE => Ok(true),
        kind::FALSE => Ok(false),
        _ => Err(Stop::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A head of a values page of the second form, written by hand: kind 3, 1,000 bytes
    /// unpacked, 120 packed, levels of 7 and 2 bytes, values not packed.
    fn second_form() -> Vec<u8> {
        vec![
            0x15, 0x06, // field 1, i32: 3
            0x15, 0xd0, 0x0f, // field 2, i32: 1,000
            0x15, 0xf0, 0x01, // field 3, i32: 120
            0x5c, // field 8, a struct
            0x15, 0x14, // its field 1: 10 values
            0x45, 0x0e, // its field 5: 7
            0x15, 0x04, // its field 6: 2
            0x12, // its field 7: false
            0x00, // the end of the struct
            0x00, // the end of the head
            0xaa, 0xbb, // the page, which the walk does not read
        ]
    }

    #[test]
    fn the_head_of_a_page_is_read_as_it_was_written() {
        let head = page_head(&second_form()).unwrap();
        assert_eq!(
            head,
            PageHead {
                length: 18,
                kind: 3,
                unpacked: 1_000,
                packed: 120,
                second: Some(Second {
                    definition: 7,
                    repetition: 2,
                    packed: false,
                }),
            }
        );
    }

    #[test]
    fn a_page_of_the_second_form_that_does_not_say_is_packed() {
        let mut bytes = second_form();
        // The truth value of field 7 is taken out.
        bytes.remove(15);
        let head = page_head(&bytes).unwrap();
        assert_eq!(head.length, 17);
        assert!(head.second.unwrap().packed);
    }

    #[test]
    fn a_negative_size_is_read_as_negative() {
        // Field 2 holds -1, which is written as the one byte 1.
        let head = page_head(&[0x15, 0x00, 0x15, 0x01, 0x15, 0x00, 0x00]).unwrap();
        assert_eq!(head.unpacked, -1);
    }

    #[test]
    fn a_size_written_long_keeps_its_low_32_bits() {
        // Field 2 holds -2,232,418,304, as the file of the night of 27 December 2026 had
        // it: the Parquet crate reads 2,062,548,992.
        let mut bytes = vec![0x15, 0x04, 0x16];
        let folded: u64 = (2_232_418_304 << 1) - 1;
        let mut rest = folded;
        while rest >= 0x80 {
            bytes.push((rest & 0x7f) as u8 | 0x80);
            rest >>= 7;
        }
        bytes.push(rest as u8);
        bytes.extend([0x15, 0x14, 0x00]);
        let head = page_head(&bytes).unwrap();
        assert_eq!(
            (head.kind, head.unpacked, head.packed),
            (2, 2_062_548_992, 10)
        );
    }

    #[test]
    fn a_head_without_one_of_its_three_numbers_is_left_to_the_crate() {
        assert_eq!(page_head(&[0x00]), Err(Stop::Unreadable));
        assert_eq!(
            page_head(&[0x15, 0x00, 0x15, 0x02, 0x00]),
            Err(Stop::Unreadable)
        );
        assert_eq!(
            page_head(&[0x25, 0x02, 0x15, 0x02, 0x00]),
            Err(Stop::Unreadable)
        );
        assert!(page_head(&[0x15, 0x00, 0x15, 0x02, 0x15, 0x02, 0x00]).is_ok());
    }

    /// The crate reads a field it knows by its place, whatever kind the file says it is.
    #[test]
    fn a_known_field_is_read_by_its_place_whatever_kind_it_says() {
        // Field 2 says it is a truth value, and a number follows all the same: 1,000.
        let head = page_head(&[0x15, 0x00, 0x11, 0xd0, 0x0f, 0x15, 0x02, 0x00]).unwrap();
        assert_eq!((head.unpacked, head.packed, head.length), (1_000, 1, 8));
        // Field 2 says it is a list, and is read as the number 1,000, not as a list of
        // 13 items.
        let head = page_head(&[0x15, 0x00, 0x19, 0xd0, 0x0f, 0x15, 0x02, 0x00]).unwrap();
        assert_eq!((head.unpacked, head.length), (1_000, 8));
        // The head of the second form, field 8, says it is a text, and is read as a struct.
        let mut bytes = second_form();
        assert_eq!(bytes[8], 0x5c);
        bytes[8] = 0x58;
        assert_eq!(page_head(&bytes), page_head(&second_form()));
        // Whether the values are packed is a truth value and nothing else.
        let mut bytes = second_form();
        assert_eq!(bytes[15], 0x12);
        bytes[15] = 0x15;
        assert_eq!(page_head(&bytes), Err(Stop::Unreadable));
    }

    /// The same in the heads inside the head: the sum of the page, the head of a page of
    /// values, that of a dictionary and that of an index.
    #[test]
    fn the_heads_inside_a_head_are_read_by_place_too() {
        let three = [0x15, 0x00, 0x15, 0x02, 0x15, 0x02];
        let with = |rest: &[u8]| {
            let mut bytes = three.to_vec();
            bytes.extend(rest);
            page_head(&bytes).map(|head| head.length)
        };
        // The sum, field 4, said to be a truth value: the number after it is read.
        assert_eq!(with(&[0x11, 0x0a, 0x00]), Ok(9));
        // The head of a page of values, field 5, with its first number said to be a text.
        assert_eq!(with(&[0x2c, 0x18, 0x0a, 0x00, 0x00]), Ok(11));
        // The head of a dictionary, field 7, the same; and its third field is a truth
        // value and nothing else.
        assert_eq!(with(&[0x4c, 0x18, 0x0a, 0x00, 0x00]), Ok(11));
        assert_eq!(with(&[0x4c, 0x15, 0x0a, 0x18, 0x02, 0x00, 0x00]), Ok(13));
        assert_eq!(
            with(&[0x4c, 0x15, 0x0a, 0x15, 0x00, 0x11, 0x00, 0x00]),
            Ok(14)
        );
        assert_eq!(
            with(&[0x4c, 0x15, 0x0a, 0x15, 0x00, 0x15, 0x00, 0x00]),
            Err(Stop::Unreadable)
        );
        // The head of an index, field 6, has no field of its own: each is passed over by
        // its kind, a number here and then a text of two bytes.
        assert_eq!(
            with(&[0x3c, 0x15, 0x0a, 0x18, 0x02, 9, 9, 0x00, 0x00]),
            Ok(15)
        );
    }

    /// A field the crate does not know is passed over by the kind it says it is.
    #[test]
    fn a_field_that_is_not_known_is_passed_over_by_its_kind() {
        // After the three numbers, field 9: a list of 3 numbers, then a struct in a struct.
        let bytes = [
            0x15, 0x00, 0x15, 0x02, 0x15, 0x02, // the three numbers
            0x69, 0x35, 0x02, 0x04, 0x06, // field 9, a list of three numbers
            0x1c, 0x1c, 0x15, 0x02, 0x00, 0x00, // field 10, a struct that holds a struct
            0x00,
        ];
        assert_eq!(page_head(&bytes).map(|head| head.length), Ok(18));
        // A struct whose one field has its place written whole, as number 2 after it.
        let whole_place = [
            0x15, 0x00, 0x15, 0x02, 0x15, 0x02, // the three numbers
            0x6c, 0x05, 0x04, 0x0a, 0x00, // field 9: a struct of one number at place 2
            0x00,
        ];
        assert_eq!(page_head(&whole_place).map(|head| head.length), Ok(12));
        // A list of 3 truth values takes no bytes after its head, where the crate passes
        // over it.
        let truths = [
            0x15, 0x00, 0x15, 0x02, 0x15, 0x02, 0x69, 0x31, 0x00, // the head
            0xaa, 0xbb, 0xcc, // the page
        ];
        assert_eq!(page_head(&truths).map(|head| head.length), Ok(9));
        // A list of 2,000,000,000 truth values, which take no bytes: more than the bytes
        // left.
        let vast = [
            0x15, 0x00, 0x15, 0x02, 0x15, 0x02, 0x69, 0xf1, 0x80, 0xa8, 0xd6, 0xb9, 0x07, 0x00,
        ];
        assert_eq!(page_head(&vast), Err(Stop::Vast));
        // In the head of a page of values, the statistics, field 5, are passed over.
        let with_statistics = [
            0x15, 0x00, 0x15, 0x02, 0x15, 0x02, // the three numbers
            0x2c, 0x15, 0x02, 0x15, 0x00, 0x15, 0x00, 0x15, 0x00, // field 5, four numbers
            0x1c, 0x18, 0x02, 0xaa, 0xbb, 0x00, // its statistics: a text of 2 bytes
            0x00, 0x00,
        ];
        assert_eq!(page_head(&with_statistics).map(|head| head.length), Ok(23));
    }

    #[test]
    fn a_head_that_ends_early_is_left_to_the_crate() {
        let bytes = second_form();
        for length in 0..18 {
            assert_eq!(
                page_head(&bytes[..length]),
                Err(Stop::Unreadable),
                "{length}"
            );
        }
        // A kind of field the form has not got.
        assert_eq!(page_head(&[0x1e, 0x00]), Err(Stop::Unreadable));
    }

    #[test]
    fn a_text_longer_than_the_bytes_left_is_vast() {
        // The three numbers of a head, and then field 9, which the crate does not know: a
        // text of 5 bytes, with 5 bytes after it and then with 4.
        let begun = [
            0x15, 0x00, 0x15, 0x02, 0x15, 0x02, 0x68, 0x05, 1, 2, 3, 4, 5, 0x00,
        ];
        assert_eq!(page_head(&begun).map(|head| head.length), Ok(14));
        assert_eq!(page_head(&begun[..12]), Err(Stop::Vast));
        // A length no machine has.
        let mut vast = begun[..7].to_vec();
        vast.extend([0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0x00]);
        assert_eq!(page_head(&vast), Err(Stop::Vast));
    }

    #[test]
    fn a_list_of_more_items_than_bytes_is_vast() {
        // Field 4, a list of structs: 3 empty structs, written short and written long.
        assert!(!footer_is_vast(&[0x49, 0x3c, 0x00, 0x00, 0x00, 0x00]));
        assert!(!footer_is_vast(&[0x49, 0xfc, 0x03, 0x00, 0x00, 0x00, 0x00]));
        // 16,777,216 structs in a footer of 9 bytes.
        let vast = [0x49, 0xfc, 0x80, 0x80, 0x80, 0x08, 0x00, 0x00, 0x00];
        assert!(footer_is_vast(&vast));
        // As many items as there are bytes left is the most a list can hold: 5 single bytes
        // in the 5 bytes left, and then 6.
        assert!(!footer_is_vast(&[0x49, 0x53, 9, 9, 9, 9, 9]));
        assert!(footer_is_vast(&[0x49, 0x63, 9, 9, 9, 9, 9]));
    }

    #[test]
    fn a_map_of_more_items_than_bytes_is_vast() {
        // Field 1, a map of 2 pairs of bytes; then one that says 100 pairs.
        assert!(!footer_is_vast(&[0x1b, 0x02, 0x33, 1, 2, 3, 4, 0x00]));
        assert!(footer_is_vast(&[0x1b, 0x64, 0x33, 1, 2, 3, 4, 0x00]));
    }

    #[test]
    fn a_footer_the_walk_cannot_follow_is_not_called_vast() {
        assert!(!footer_is_vast(&[]));
        assert!(!footer_is_vast(&[0x1e]));
        // Structs inside structs, deeper than the walk goes.
        assert!(!footer_is_vast(&[0x1c; 200]));
    }

    #[test]
    fn lists_inside_lists_are_walked() {
        // Field 2, a list of 2 lists of i32: [1, 2] and [3].
        let nested = [0x29, 0x29, 0x25, 0x02, 0x04, 0x15, 0x06, 0x00];
        assert!(!footer_is_vast(&nested));
        // The inner list says 14 items, with 2 bytes after it.
        let vast = [0x29, 0x19, 0xe5, 0x02, 0x00];
        assert!(footer_is_vast(&vast));
    }
}
