//! A walk over the footer and the page heads of a Parquet file, before the Parquet crate
//! reads them (release 0.12.0, steps 7a and 7c).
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
//!
//! The crate (60.0.0) takes a field it knows by its place alone and reads it as what the
//! format says it is, whatever kind the file says; a field it does not know it passes over
//! by the kind the file says. The walk reads the footer and a page's head the same way,
//! struct by struct, so that it meets each list where the crate will meet it. A walk that
//! trusted the kinds would part from the crate at the first field written as another kind,
//! and hold one list to the bound while the crate read another.
//!
//! Where the crate passes over a list of truth values it takes no byte for one and goes
//! through them one at a time: 2,147,483,647 of them keep it at work for seconds with
//! nothing read. The format writes each as a byte, so more of them in a footer, or in the
//! heads of a column's pages, than there are bytes is damage too.

/// Why a walk ended before the end of what it walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// A list, a map or a text says it holds more than the bytes left can be.
    Vast,
    /// The schema nests its columns in more groups, one inside the other, than
    /// [`DEEPEST_SCHEMA`].
    Deep,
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

/// How many groups, one inside the other, the columns of a schema may lie in below its root.
///
/// The Parquet crate builds a schema, and then the readers of its columns, by functions that
/// call themselves once for each level, with no limit: a schema nested 12,000 deep overflowed
/// the 64 megabytes of stack the engine runs on, some 5,500 bytes a level, and in a browser
/// the stack is 8 megabytes. The crate itself goes 64 deep into a value it passes over. No
/// file of data comes near: a list of lists of lists takes six groups.
pub(crate) const DEEPEST_SCHEMA: usize = 64;

/// The fewest bytes a row group takes that the crate reads to its end: its list of columns
/// (two bytes), its bytes and its rows (two each), all three of which the crate asks for,
/// and its end.
const ROW_GROUP: usize = 7;

/// The fewest bytes an element of the schema takes: its name, which the crate asks for (two
/// bytes with no letter), and its end. The same for a pair of key and value.
const NAMED: usize = 3;

struct Walk<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The truth values that may still be passed over without a byte read: as many, at the
    /// start, as the walk has bytes.
    free: usize,
}

impl<'a> Walk<'a> {
    fn over(bytes: &'a [u8]) -> Self {
        Walk {
            bytes,
            at: 0,
            free: bytes.len(),
        }
    }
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

    /// Passes over `said` truth values of a list or a map in a field the crate does not
    /// know, where they take no byte. They are held to the bytes of the whole walk.
    fn spend(&mut self, said: u64) -> Result<(), Stop> {
        let items = usize::try_from(said).map_err(|_| Stop::Vast)?;
        self.free = self.free.checked_sub(items).ok_or(Stop::Vast)?;
        Ok(())
    }

    /// A number the crate reads where it knows the field, whatever kind the field says.
    fn known_number(&mut self) -> Result<(), Stop> {
        self.number().map(|_| ())
    }

    /// A text, or a run of bytes: its length and then as many bytes.
    fn text(&mut self) -> Result<(), Stop> {
        let said = self.number()?;
        let length = self.items(said)?;
        self.skip(length)
    }

    /// A struct that must have no field, as the crate reads a choice of a union that holds
    /// nothing: one byte, the end of the struct.
    fn nothing(&mut self) -> Result<(), Stop> {
        match self.byte()? {
            0 => Ok(()),
            _ => Err(Stop::Unreadable),
        }
    }

    /// A union: one field, which `chosen` reads, and then the end. The crate refuses a
    /// union with no field and one with a second.
    fn one_of(
        &mut self,
        chosen: impl FnOnce(&mut Self, i16, u8) -> Result<(), Stop>,
    ) -> Result<(), Stop> {
        let (place, of) = self.field(0)?.ok_or(Stop::Unreadable)?;
        chosen(self, place, of)?;
        match self.field(place)? {
            None => Ok(()),
            Some(_) => Err(Stop::Unreadable),
        }
    }

    /// The head of a list the crate reads item by item where it knows the field: the number
    /// of its items. The crate refuses a list of another kind of item than `of`, and one
    /// written without its kind. An item takes `least` bytes or more, and the crate makes
    /// room for as many items as the list says before it reads one, so a list that says
    /// more than the bytes left can hold is damage.
    fn list(&mut self, of: u8, least: usize) -> Result<usize, Stop> {
        let head = self.byte()?;
        if head == 0 || Self::of_items(head & 0x0f)? != of {
            return Err(Stop::Unreadable);
        }
        let said = match head >> 4 {
            15 => self.number()?,
            few => u64::from(few),
        };
        if said > i32::MAX as u64 {
            return Err(Stop::Unreadable);
        }
        let items = said as usize;
        match items.checked_mul(least) {
            Some(bytes) if bytes <= self.left() => Ok(items),
            _ => Err(Stop::Vast),
        }
    }

    /// A list of numbers of the kind `of`.
    fn numbers(&mut self, of: u8) -> Result<(), Stop> {
        for _ in 0..self.list(of, 1)? {
            self.known_number()?;
        }
        Ok(())
    }

    /// The footer, as the crate reads it: the version, the schema, the number of rows, the
    /// row groups, the pairs of key and value, who wrote the file and the orders of the
    /// columns.
    fn footer(&mut self) -> Result<(), Stop> {
        let mut schema_read = false;
        self.fields(|walk, place, _| {
            match place {
                1 | 3 => walk.known_number()?,
                // The schema is read once. A second one is passed over by its kind.
                2 if !schema_read => {
                    walk.schema()?;
                    schema_read = true;
                }
                // The crate refuses row groups that come before the schema.
                4 if !schema_read => return Err(Stop::Unreadable),
                4 => {
                    for _ in 0..walk.list(kind::STRUCT, ROW_GROUP)? {
                        walk.row_group()?;
                    }
                }
                5 => {
                    for _ in 0..walk.list(kind::STRUCT, NAMED)? {
                        walk.fields(|walk, place, _| match place {
                            1 | 2 => walk.text().map(|()| true),
                            _ => Ok(false),
                        })?;
                    }
                }
                6 => walk.text()?,
                // The order of each column: a union of choices that hold nothing. The
                // crate passes over a choice it does not know.
                7 => {
                    for _ in 0..walk.list(kind::STRUCT, 1)? {
                        walk.one_of(|walk, place, of| match place {
                            1..=3 => walk.nothing(),
                            _ => walk.pass(of, DEEPEST),
                        })?;
                    }
                }
                _ => return Ok(false),
            }
            Ok(true)
        })
    }

    /// The schema: a list of elements, each a column or a group of columns that says how
    /// many of the elements after it are its children. The crate builds the tree by a
    /// function that calls itself for each child of a group, so the groups open at each
    /// element are counted here as that function would stand in them.
    fn schema(&mut self) -> Result<(), Stop> {
        let elements = self.list(kind::STRUCT, NAMED)?;
        // The children still to come of each group that is open, the root first.
        let mut open = [0usize; DEEPEST_SCHEMA + 1];
        let mut groups = 0;
        for at in 0..elements {
            let mut children = None;
            self.fields(|walk, place, _| {
                match place {
                    1..=3 | 6..=9 => walk.known_number()?,
                    4 => walk.text()?,
                    5 => children = Some(walk.signed()? as i32),
                    10 => walk.logical()?,
                    _ => return Ok(false),
                }
                Ok(true)
            })?;
            // The crate makes room for as many children as a group says before it looks
            // for the first. Each child is an element after the group.
            let after = elements - 1 - at;
            // A negative number of children is the crate's to refuse.
            let children = children
                .and_then(|said| usize::try_from(said).ok())
                .unwrap_or(0);
            if children > after {
                return Err(Stop::Vast);
            }
            // The element is a child of the group it lies in. Where no group is open it is
            // a root, which the crate reads as it reads the first.
            if groups > 0 {
                open[groups - 1] -= 1;
            }
            if children > 0 {
                if groups > DEEPEST_SCHEMA {
                    return Err(Stop::Deep);
                }
                open[groups] = children;
                groups += 1;
            }
            // A group whose last child this was is closed, and so the groups above it.
            while groups > 0 && open[groups - 1] == 0 {
                groups -= 1;
            }
        }
        Ok(())
    }

    /// What a column of the schema holds, said the newer way: a union.
    fn logical(&mut self) -> Result<(), Stop> {
        self.one_of(|walk, place, of| match place {
            // Text, a map, a list, a date and the other choices that hold nothing.
            1..=4 | 6 | 11..=15 | 19 => walk.nothing(),
            // A decimal: its scale and its precision.
            5 => walk.fields(|walk, place, _| match place {
                1 | 2 => walk.known_number().map(|()| true),
                _ => Ok(false),
            }),
            // A time of day or a moment: whether it is in universal time, and its unit,
            // a union of three choices that hold nothing.
            7 | 8 => walk.fields(|walk, place, of| match place {
                1 => truth(of).map(|_| true),
                2 => walk
                    .one_of(|walk, place, _| match place {
                        1..=3 => walk.nothing(),
                        _ => Err(Stop::Unreadable),
                    })
                    .map(|()| true),
                _ => Ok(false),
            }),
            // A whole number: its width, one byte, and whether it has a sign.
            10 => walk.fields(|walk, place, of| match place {
                1 => walk.skip(1).map(|()| true),
                2 => truth(of).map(|_| true),
                _ => Ok(false),
            }),
            // A variant: its version, one byte.
            16 => walk.fields(|walk, place, _| match place {
                1 => walk.skip(1).map(|()| true),
                _ => Ok(false),
            }),
            // A shape on a plane: its system of coordinates, a text.
            17 => walk.fields(|walk, place, _| match place {
                1 => walk.text().map(|()| true),
                _ => Ok(false),
            }),
            // A shape on the globe: the same, and how its edges run.
            18 => walk.fields(|walk, place, _| match place {
                1 => walk.text().map(|()| true),
                2 => walk.known_number().map(|()| true),
                _ => Ok(false),
            }),
            _ => walk.pass(of, DEEPEST),
        })
    }

    /// A row group: its columns, its bytes and its rows, the columns it is sorted by, where
    /// it begins and its number.
    fn row_group(&mut self) -> Result<(), Stop> {
        self.fields(|walk, place, _| {
            match place {
                1 => {
                    for _ in 0..walk.list(kind::STRUCT, 1)? {
                        walk.column_chunk()?;
                    }
                }
                2 | 3 | 5 | 7 => walk.known_number()?,
                4 => {
                    for _ in 0..walk.list(kind::STRUCT, 1)? {
                        walk.fields(|walk, place, of| match place {
                            1 => walk.known_number().map(|()| true),
                            2 | 3 => truth(of).map(|_| true),
                            _ => Ok(false),
                        })?;
                    }
                }
                _ => return Ok(false),
            }
            Ok(true)
        })
    }

    /// The part of a column that lies in one row group: a file it may lie in, where it
    /// begins, what it holds and where its indexes are.
    fn column_chunk(&mut self) -> Result<(), Stop> {
        self.fields(|walk, place, _| {
            match place {
                1 => walk.text()?,
                2 | 4..=7 => walk.known_number()?,
                3 => walk.column()?,
                _ => return Ok(false),
            }
            Ok(true)
        })
    }

    /// What a column holds in one row group. The crate passes over its path in the schema
    /// and its own pairs of key and value, fields 3 and 8.
    fn column(&mut self) -> Result<(), Stop> {
        self.fields(|walk, place, _| {
            match place {
                1 | 4..=7 | 9..=11 | 14 | 15 => walk.known_number()?,
                // The ways its values are written.
                2 => walk.numbers(kind::I32)?,
                // Its statistics: the least and the largest value as bytes, counts, and
                // whether the two values are exact.
                12 => walk.fields(|walk, place, of| match place {
                    1 | 2 | 5 | 6 => walk.text().map(|()| true),
                    3 | 4 | 9 => walk.known_number().map(|()| true),
                    7 | 8 => truth(of).map(|_| true),
                    _ => Ok(false),
                })?,
                // How many pages are written each way: three numbers a time.
                13 => {
                    for _ in 0..walk.list(kind::STRUCT, 1)? {
                        walk.fields(|walk, place, _| match place {
                            1..=3 => walk.known_number().map(|()| true),
                            _ => Ok(false),
                        })?;
                    }
                }
                // The sizes of its values: a number and two lists of counts.
                16 => walk.fields(|walk, place, _| match place {
                    1 => walk.known_number().map(|()| true),
                    2 | 3 => walk.numbers(kind::I64).map(|()| true),
                    _ => Ok(false),
                })?,
                // For shapes: the box they lie in, up to eight numbers of eight bytes, and
                // the kinds of shape.
                17 => walk.fields(|walk, place, _| match place {
                    1 => walk
                        .fields(|walk, place, _| match place {
                            1..=8 => walk.skip(8).map(|()| true),
                            _ => Ok(false),
                        })
                        .map(|()| true),
                    2 => walk.numbers(kind::I32).map(|()| true),
                    _ => Ok(false),
                })?,
                _ => return Ok(false),
            }
            Ok(true)
        })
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
            kind::BINARY => self.text(),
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
                if items_of == kind::TRUE {
                    return self.spend(said);
                }
                for _ in 0..self.items(said)? {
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
                if key == kind::TRUE && value == kind::TRUE {
                    return self.spend(said);
                }
                for _ in 0..self.items(said)? {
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

/// Why the footer of a Parquet file is not given to the Parquet crate, if it is not.
///
/// [`Stop::Vast`] where it says it holds more than its bytes can be: a list, a map or a text
/// larger than the bytes of the footer that follow it, a group of the schema with more
/// children than there are elements after it, or more truth values, where they take no byte,
/// than the footer has bytes. [`Stop::Deep`] where its schema nests columns in more than
/// [`DEEPEST_SCHEMA`] groups. `None` for a whole footer, and for one the walk cannot follow,
/// which the crate refuses in its own words.
///
/// The footer is read as the crate (60.0.0) reads it without options: each field the crate
/// knows by its place, whatever kind the file says it is, and the rest passed over by kind.
pub(crate) fn footer_stops(footer: &[u8]) -> Option<Stop> {
    match Walk::over(footer).footer() {
        Err(stop @ (Stop::Vast | Stop::Deep)) => Some(stop),
        Ok(()) | Err(Stop::Unreadable) => None,
    }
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
    /// The truth values the head holds in lists the crate passes over, where they take no
    /// byte. The caller holds their sum over the pages of a column to the column's bytes.
    pub(crate) passed: usize,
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
    let mut walk = Walk::over(bytes);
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
            passed: bytes.len() - walk.free,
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

    fn footer_is_vast(footer: &[u8]) -> bool {
        footer_stops(footer) == Some(Stop::Vast)
    }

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
                passed: 0,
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

    /// A small footer, written by hand: version 1, a schema of a root and one column, no
    /// rows and no row groups. `before_end` is put before the end of the footer.
    fn small_footer(before_end: &[u8]) -> Vec<u8> {
        let mut bytes = vec![
            0x15, 0x02, // field 1, the version: 1
            0x19, 0x2c, // field 2, the schema: a list of 2 structs
            0x48, 0x01, b'r', 0x15, 0x02, 0x00, // the root: its name, and 1 child
            0x15, 0x02, 0x25, 0x00, 0x18, 0x01, b'x', 0x00, // a column of whole numbers
            0x16, 0x00, // field 3, the rows: 0
            0x19, 0x0c, // field 4, the row groups: a list of no structs
        ];
        bytes.extend(before_end);
        bytes.push(0x00);
        bytes
    }

    /// A field at place 100, which no struct of the format has, written whole: a list of
    /// 2,000,000,000 truth values.
    const TRUTHS: [u8; 9] = [0x09, 0xc8, 0x01, 0xf1, 0x80, 0xa8, 0xd6, 0xb9, 0x07];

    #[test]
    fn a_whole_footer_is_not_vast() {
        assert_eq!(Walk::over(&small_footer(&[])).footer(), Ok(()));
        assert!(!footer_is_vast(&small_footer(&[])));
    }

    #[test]
    fn a_list_of_more_items_than_bytes_is_vast() {
        // Field 9, a list of structs: 3 empty structs, written short and written long.
        assert!(!footer_is_vast(&small_footer(&[
            0x59, 0x3c, 0x00, 0x00, 0x00
        ])));
        assert!(!footer_is_vast(&small_footer(&[
            0x59, 0xfc, 0x03, 0x00, 0x00, 0x00
        ])));
        // 16,777,216 structs with 4 bytes after them.
        assert!(footer_is_vast(&small_footer(&[
            0x59, 0xfc, 0x80, 0x80, 0x80, 0x08, 0x00, 0x00, 0x00
        ])));
        // As many items as there are bytes left is the most a list can hold: 5 single bytes
        // in the 5 bytes left, and then 6. The last of them is the end of the footer.
        assert!(!footer_is_vast(&small_footer(&[0x59, 0x53, 9, 9, 9, 9])));
        assert!(footer_is_vast(&small_footer(&[0x59, 0x63, 9, 9, 9, 9])));
    }

    #[test]
    fn a_map_of_more_items_than_bytes_is_vast() {
        // Field 9, a map of 2 pairs of bytes; then one that says 100 pairs.
        assert!(!footer_is_vast(&small_footer(&[
            0x5b, 0x02, 0x33, 1, 2, 3, 4
        ])));
        assert!(footer_is_vast(&small_footer(&[
            0x5b, 0x64, 0x33, 1, 2, 3, 4
        ])));
    }

    #[test]
    fn a_footer_the_walk_cannot_follow_is_not_called_vast() {
        assert!(!footer_is_vast(&[]));
        assert!(!footer_is_vast(&[0x1e]));
        // Structs inside structs in a field the crate does not know, deeper than it goes.
        let mut deep = vec![0x9c];
        deep.extend([0x1c; 200]);
        assert!(!footer_is_vast(&deep));
        // Row groups before a schema, which the crate refuses.
        assert_eq!(
            Walk::over(&[0x49, 0x0c, 0x00]).footer(),
            Err(Stop::Unreadable)
        );
    }

    #[test]
    fn lists_inside_lists_are_walked() {
        // Field 9, a list of 2 lists of i32: [1, 2] and [3].
        let nested = [0x59, 0x29, 0x25, 0x02, 0x04, 0x15, 0x06];
        assert_eq!(Walk::over(&small_footer(&nested)).footer(), Ok(()));
        // The inner list says 14 items, with 2 bytes after it.
        assert!(footer_is_vast(&small_footer(&[0x59, 0x19, 0xe5, 0x02])));
    }

    /// Truth values in a list or a map of a field the crate does not know take no byte
    /// there. They are held to the bytes of the whole footer, however many lists they are
    /// in.
    #[test]
    fn truth_values_that_take_no_byte_are_held_to_the_bytes_of_the_footer() {
        assert!(footer_is_vast(&small_footer(&TRUTHS)));
        // A map of 2,000,000,000 truth values to truth values.
        assert!(footer_is_vast(&small_footer(&[
            0x5b, 0x80, 0xa8, 0xd6, 0xb9, 0x07, 0x11
        ])));
        // The footer has 22 bytes and its end. A list of 12 truth values, written in two
        // bytes, brings it to 25: one list is within them, two are 24 in a footer of 27,
        // and three are 36 truth values in a footer of 29 bytes.
        let one = [0x59, 0xc1];
        let more = [0x19, 0xc1];
        assert_eq!(small_footer(&[]).len(), 23);
        assert!(!footer_is_vast(&small_footer(&one)));
        assert!(!footer_is_vast(&small_footer(&[one, more].concat())));
        assert!(footer_is_vast(&small_footer(&[one, more, more].concat())));
        // The same number as bytes: 11 and then 17 truth values in a footer of 28 bytes,
        // and one more than that.
        let exact = [0x59, 0xb1, 0x19, 0xf1, 0x11];
        assert_eq!(small_footer(&exact).len(), 28);
        assert!(!footer_is_vast(&small_footer(&exact)));
        let exact = [0x59, 0xc1, 0x19, 0xf1, 0x11];
        assert!(footer_is_vast(&small_footer(&exact)));
    }

    /// The crate reads a field of the footer that it knows by its place, whatever kind the
    /// file says it is, and the bytes after it are read from where the crate stands.
    #[test]
    fn a_known_field_of_the_footer_is_read_by_its_place() {
        // The number of rows, field 3, written as a text of 9 bytes: the crate reads the
        // number 9 as a count of rows and then the nine bytes as fields, a list of truth
        // values among them. A walk by kinds passes over the nine bytes as the text.
        let mut hidden = small_footer(&[]);
        assert_eq!(hidden[18..20], [0x16, 0x00]);
        hidden.splice(18..20, [[0x18, 0x09].as_slice(), &TRUTHS].concat());
        assert!(footer_is_vast(&hidden));
        // A text in a field the crate does not know, of the same nine bytes: passed over.
        let shown = small_footer(&[[0x58, 0x09].as_slice(), &TRUTHS].concat());
        assert_eq!(Walk::over(&shown).footer(), Ok(()));
        // The version written as a text, the rows as a list: read as numbers.
        let mut odd = small_footer(&[]);
        odd[0] = 0x18;
        odd[18] = 0x19;
        assert_eq!(Walk::over(&odd).footer(), Ok(()));
        // A second schema is passed over by its kind: here a text of the nine bytes.
        let mut second = small_footer(&[]);
        second.splice(18..18, [[0x08, 0x04, 0x09].as_slice(), &TRUTHS].concat());
        assert_eq!(Walk::over(&second).footer(), Ok(()));
        // The first schema is read as a list of structs and nothing else.
        let mut first = small_footer(&[]);
        first[2] = 0x18;
        assert_eq!(Walk::over(&first).footer(), Ok(()));
        first[3] = 0x25;
        assert_eq!(Walk::over(&first).footer(), Err(Stop::Unreadable));
    }

    /// A list the crate reads where it knows the field: it makes room for as many items as
    /// the list says, so the list is held to the fewest bytes its items can take.
    #[test]
    fn a_known_list_is_held_to_the_fewest_bytes_its_items_take() {
        // Row groups: 7 bytes each at the least. After the head of the list come the
        // bytes put here and the end of the footer.
        let groups = |said: u8, after: usize| {
            let mut bytes = small_footer(&[]);
            assert_eq!(bytes[21..], [0x0c, 0x00]);
            bytes.splice(21..23, [0xfc, said]);
            bytes.extend(vec![0xff; after]);
            footer_is_vast(&bytes)
        };
        assert!(!groups(2, 14));
        assert!(groups(2, 13));
        assert!(groups(3, 20));
        // Elements of the schema: 3 bytes each at the least.
        let elements = |said: u8, after: usize| {
            let mut bytes = vec![0x15, 0x02, 0x19, 0xfc, said];
            bytes.extend(vec![0xff; after]);
            footer_is_vast(&bytes)
        };
        assert!(!elements(4, 12));
        assert!(elements(4, 11));
        // Pairs of key and value, field 5: the same.
        let pairs = |said: u8, after: usize| {
            let mut bytes = small_footer(&[]);
            bytes.pop();
            bytes.extend([0x19, 0xfc, said]);
            bytes.extend(vec![0xff; after]);
            footer_is_vast(&bytes)
        };
        assert!(!pairs(4, 12));
        assert!(pairs(4, 11));
    }

    /// A group of the schema says how many of the elements after it are its children, and
    /// the crate makes room for as many before it looks for the first.
    #[test]
    fn a_group_with_more_children_than_elements_after_it_is_vast() {
        let with_children = |said: &[u8]| {
            let mut bytes = small_footer(&[]);
            assert_eq!(bytes[7..9], [0x15, 0x02]);
            bytes.splice(8..9, said.iter().copied());
            footer_is_vast(&bytes)
        };
        // One element follows the root: 1 child, and then 2.
        assert!(!with_children(&[0x02]));
        assert!(with_children(&[0x04]));
        // 1,000,000,000 children.
        assert!(with_children(&[0x80, 0xa8, 0xd6, 0xb9, 0x07]));
        // A negative number of children, which the crate refuses, and none.
        assert!(!with_children(&[0x01]));
        assert!(!with_children(&[0x00]));
        // The last element says it has one child, and nothing follows it.
        let mut bytes = small_footer(&[]);
        bytes.splice(17..17, [0x15, 0x02]);
        assert!(footer_is_vast(&bytes));
    }

    /// Every struct of the footer the crate reads field by field passes over a field it
    /// does not know. The list of truth values is put before the end of each in turn.
    #[test]
    fn a_field_that_is_not_known_is_met_in_every_struct_of_the_footer() {
        // A footer with one of each struct. The numbers are the places where a struct
        // ends, at which the field is put.
        let mut bytes = vec![0x15, 0x02, 0x19, 0x4c];
        let mut ends = Vec::new();
        let mut end = |bytes: &mut Vec<u8>| {
            ends.push(bytes.len());
            bytes.push(0x00);
        };
        // The schema: the root with three children.
        bytes.extend([0x48, 0x01, b'r', 0x15, 0x06]);
        end(&mut bytes);
        // A decimal: its type, repetition and name, then field 10, the union, choice 5.
        bytes.extend([0x15, 0x02, 0x25, 0x00, 0x18, 0x01, b'a', 0x6c, 0x5c]);
        bytes.extend([0x15, 0x04, 0x15, 0x12]);
        end(&mut bytes);
        bytes.push(0x00);
        end(&mut bytes);
        // A moment: choice 8, in universal time, its unit choice 2.
        bytes.extend([0x15, 0x02, 0x25, 0x00, 0x18, 0x01, b'b', 0x6c, 0x8c]);
        bytes.extend([0x11, 0x1c, 0x2c, 0x00, 0x00]);
        end(&mut bytes);
        bytes.push(0x00);
        end(&mut bytes);
        // A whole number: choice 10, 8 bits, with a sign.
        bytes.extend([0x15, 0x02, 0x25, 0x00, 0x18, 0x01, b'c', 0x6c, 0xac]);
        bytes.extend([0x13, 0x08, 0x11]);
        end(&mut bytes);
        bytes.push(0x00);
        end(&mut bytes);
        // The rows, and one row group of one column.
        bytes.extend([0x16, 0x00, 0x19, 0x1c, 0x19, 0x1c]);
        // The column: where it begins, and field 3, what it holds.
        bytes.extend([0x26, 0x08, 0x1c]);
        bytes.extend([0x15, 0x02, 0x19, 0x15, 0x00, 0x25, 0x00, 0x16, 0x02]);
        // Its statistics, field 12: the count of missing values.
        bytes.extend([0x7c, 0x36, 0x00]);
        end(&mut bytes);
        // How its pages are written, field 13: a list of one struct of three numbers.
        bytes.extend([0x19, 0x1c, 0x15, 0x00, 0x15, 0x00, 0x15, 0x02]);
        end(&mut bytes);
        // The sizes of its values, field 16: a number and a list of two counts.
        bytes.extend([0x3c, 0x16, 0x00, 0x19, 0x26, 0x02, 0x04]);
        end(&mut bytes);
        // For shapes, field 17: a box of one number, and a list of one kind of shape.
        bytes.extend([0x1c, 0x1c, 0x17, 0, 0, 0, 0, 0, 0, 0, 0]);
        end(&mut bytes);
        bytes.extend([0x19, 0x15, 0x02]);
        end(&mut bytes);
        // The end of what the column holds, and of the column.
        end(&mut bytes);
        end(&mut bytes);
        // The bytes and the rows of the row group, and what it is sorted by.
        bytes.extend([0x16, 0x00, 0x16, 0x00, 0x19, 0x1c, 0x15, 0x00, 0x11, 0x12]);
        end(&mut bytes);
        end(&mut bytes);
        // A pair of key and value, field 5; who wrote the file; the order of a column.
        bytes.extend([0x19, 0x1c, 0x18, 0x01, b'k', 0x18, 0x01, b'v']);
        end(&mut bytes);
        bytes.extend([0x18, 0x01, b'w', 0x19, 0x1c, 0x1c, 0x00, 0x00]);
        end(&mut bytes);
        assert_eq!(Walk::over(&bytes).footer(), Ok(()), "{bytes:02x?}");
        assert_eq!(ends.len(), 18);
        for at in ends {
            let mut with = bytes.clone();
            with.splice(at..at, TRUTHS);
            assert!(footer_is_vast(&with), "at {at}: {with:02x?}");
            // The same nine bytes as a text of a field that is not known are passed over.
            let mut shown = bytes.clone();
            shown.splice(
                at..at,
                [[0x08, 0xc8, 0x01, 0x06].as_slice(), &TRUTHS[3..]].concat(),
            );
            assert_eq!(Walk::over(&shown).footer(), Ok(()), "at {at}");
        }
    }

    /// What the crate refuses ends the walk where the crate ends: a list it knows written
    /// without its kind, a truth value written as another kind, a unit of time there is
    /// not. Past such a place the crate reads nothing, so nothing after it is held.
    #[test]
    fn what_the_crate_refuses_ends_the_walk() {
        // A schema written as a list without its kind.
        assert_eq!(
            Walk::over(&[0x15, 0x02, 0x19, 0x00, 0x16, 0x00, 0x00]).footer(),
            Err(Stop::Unreadable)
        );
        // A column a row group is sorted by: its number, then whether it descends, written
        // as a truth value and then as a number.
        let sorted = |descends: &[u8]| {
            let mut bytes = vec![0x49, 0x1c, 0x15, 0x00];
            bytes.extend(descends);
            bytes.extend([0x00, 0x00]);
            Walk::over(&bytes).row_group()
        };
        assert_eq!(sorted(&[0x11]), Ok(()));
        assert_eq!(sorted(&[0x15, 0x00]), Err(Stop::Unreadable));
        // The statistics of a column, field 12: whether the largest value is exact.
        let exact = |is: &[u8]| {
            let mut bytes = vec![0xcc];
            bytes.extend(is);
            bytes.extend([0x00, 0x00]);
            Walk::over(&bytes).column()
        };
        assert_eq!(exact(&[0x72]), Ok(()));
        assert_eq!(exact(&[0x75, 0x00]), Err(Stop::Unreadable));
        // A whole number, choice 10 of what a column holds: whether it has a sign.
        let signed = |has: &[u8]| {
            let mut bytes = vec![0xac, 0x13, 0x08];
            bytes.extend(has);
            bytes.extend([0x00, 0x00]);
            Walk::over(&bytes).logical()
        };
        assert_eq!(signed(&[0x11]), Ok(()));
        assert_eq!(signed(&[0x15, 0x00]), Err(Stop::Unreadable));
        // A moment, choice 8: its unit, a union, with choice 3 and with choice 4, which
        // there is not.
        let unit =
            |choice: u8| Walk::over(&[0x8c, 0x11, 0x1c, choice, 0x00, 0x00, 0x00, 0x00]).logical();
        assert_eq!(unit(0x3c), Ok(()));
        assert_eq!(unit(0x4c), Err(Stop::Unreadable));
    }

    /// The choices of what a column holds that hold nothing are read as one byte, the end
    /// of an empty struct, whatever kind the file says: here each is written as a truth
    /// value, which by its kind would take no byte. A choice the crate does not know is
    /// passed over by that kind, and the bytes after it are read from another place.
    #[test]
    fn a_choice_that_holds_nothing_is_one_byte_whatever_kind_it_says() {
        let with_choice = |choice: i16| {
            let mut bytes = vec![0x15, 0x02, 0x19, 0x2c, 0x48, 0x01, b'r', 0x15, 0x02, 0x00];
            bytes.extend([0x15, 0x02, 0x25, 0x00, 0x18, 0x01, b'x', 0x6c]);
            match choice {
                1..=15 => bytes.push((choice as u8) << 4 | 0x01),
                _ => bytes.extend([0x01, (choice as u8) << 1]),
            }
            // The byte of the empty struct, the end of the union and of the element; then
            // a field the crate does not know, with the long list.
            bytes.extend([0x00, 0x00, 0x00]);
            bytes.extend(TRUTHS);
            bytes.push(0x00);
            Walk::over(&bytes).footer()
        };
        for choice in [1, 2, 3, 4, 6, 11, 12, 13, 14, 15, 19] {
            assert_eq!(with_choice(choice), Err(Stop::Vast), "{choice}");
        }
        // Choices there are not: no byte is taken for the truth value, so the union ends a
        // byte sooner, and the footer ends at the byte left over, before the list.
        for choice in [9, 20, 21] {
            assert_eq!(with_choice(choice), Ok(()), "{choice}");
        }
    }

    /// The choice of a union that the crate does not know is passed over by its kind, in
    /// what a column holds and in the order of a column. A unit of time it does not know
    /// is refused.
    #[test]
    fn a_choice_that_is_not_known_is_passed_over_by_its_kind() {
        // The order of a column, field 7 of the footer: choice 9, a list of truth values.
        let order = |choice: &[u8]| {
            let mut bytes = small_footer(&[]);
            bytes.pop();
            bytes.extend([0x39, 0x1c]);
            bytes.extend(choice);
            bytes.extend([0x00, 0x00]);
            Walk::over(&bytes).footer()
        };
        assert_eq!(order(&[0x1c, 0x00]), Ok(()));
        assert_eq!(order(&[0x99, 0x31]), Ok(()));
        assert_eq!(
            order(&[0x99, 0xf1, 0x80, 0xa8, 0xd6, 0xb9, 0x07]),
            Err(Stop::Vast)
        );
        // A choice that holds nothing, with a field in it; and a union of two choices.
        assert_eq!(order(&[0x1c, 0x15, 0x00, 0x00]), Err(Stop::Unreadable));
        assert_eq!(order(&[0x1c, 0x00, 0x1c, 0x00]), Err(Stop::Unreadable));
    }

    /// A footer whose schema has one element for each number given: a group with as many
    /// children, or a column where the number is 0.
    fn schema_of(children: &[usize]) -> Vec<u8> {
        let mut bytes = vec![0x15, 0x02, 0x19, 0xfc];
        let mut count = children.len();
        while count >= 0x80 {
            bytes.push((count & 0x7f) as u8 | 0x80);
            count >>= 7;
        }
        bytes.push(count as u8);
        for said in children {
            // The name, of no letters, and the number of children where there are any.
            bytes.extend([0x48, 0x00]);
            if *said > 0 {
                assert!(*said < 64);
                bytes.extend([0x15, (*said as u8) << 1]);
            }
            bytes.push(0x00);
        }
        bytes.extend([0x16, 0x00, 0x19, 0x0c, 0x00]);
        bytes
    }

    /// A root with one child: `depth` groups one inside the other and a column in the last.
    fn chain(depth: usize) -> Vec<usize> {
        let mut children = vec![1; depth + 1];
        children.push(0);
        children
    }

    #[test]
    fn a_schema_is_held_to_the_groups_its_columns_lie_in() {
        let stops = |children: &[usize]| footer_stops(&schema_of(children));
        assert_eq!(stops(&chain(0)), None);
        assert_eq!(stops(&chain(DEEPEST_SCHEMA)), None);
        assert_eq!(stops(&chain(DEEPEST_SCHEMA + 1)), Some(Stop::Deep));
        assert_eq!(stops(&chain(12_000)), Some(Stop::Deep));
        // The words of the refusal name the limit.
        assert!(crate::parquet::SCHEMA_DEEP.contains(&format!(" {DEEPEST_SCHEMA} ")));
    }

    /// Groups side by side are counted each by its own depth: a group that has had its last
    /// child is closed.
    #[test]
    fn groups_side_by_side_are_each_counted_from_the_root() {
        // A root with three children, each a chain as deep as may be.
        let mut wide = vec![3];
        for _ in 0..3 {
            wide.extend(&chain(DEEPEST_SCHEMA - 1));
        }
        assert_eq!(footer_stops(&schema_of(&wide)), None);
        // The third of them one deeper.
        let mut wide = vec![3];
        wide.extend(&chain(DEEPEST_SCHEMA - 1));
        wide.extend(&chain(DEEPEST_SCHEMA - 1));
        wide.extend(&chain(DEEPEST_SCHEMA));
        assert_eq!(footer_stops(&schema_of(&wide)), Some(Stop::Deep));
        // A group of two columns and then a chain: the group is closed by its second
        // column, and the chain is counted from the root.
        let mut after = vec![2, 2, 0, 0];
        after.extend(&chain(DEEPEST_SCHEMA - 1));
        assert_eq!(footer_stops(&schema_of(&after)), None);
        // Many columns under the deepest group there may be.
        let mut full = vec![1; DEEPEST_SCHEMA];
        full.push(40);
        full.extend([0; 40]);
        assert_eq!(footer_stops(&schema_of(&full)), None);
        // A group inside the last of them.
        let mut over = vec![1; DEEPEST_SCHEMA];
        over.push(40);
        over.extend([0; 39]);
        over.extend([1, 0]);
        assert_eq!(footer_stops(&schema_of(&over)), Some(Stop::Deep));
    }

    /// A root without children ends the tree, and the crate reads the elements after it as
    /// roots of their own, by the same function: they are counted from no group.
    #[test]
    fn elements_after_the_tree_are_counted_as_roots() {
        let mut second = vec![0];
        second.extend(&chain(DEEPEST_SCHEMA));
        assert_eq!(footer_stops(&schema_of(&second)), None);
        let mut second = vec![0];
        second.extend(&chain(DEEPEST_SCHEMA + 1));
        assert_eq!(footer_stops(&schema_of(&second)), Some(Stop::Deep));
        // More children said than there are elements is still the first thing refused.
        assert_eq!(footer_stops(&schema_of(&[1, 5, 0])), Some(Stop::Vast));
    }
}
