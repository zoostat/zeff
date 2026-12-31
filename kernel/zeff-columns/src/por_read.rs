//! An SPSS portable file, `.por`, read as a table (Language Reference, sections 4.3 and 6.1;
//! release 0.12.0, step 8c).
//!
//! A portable file is the older way SPSS carried a file from one kind of machine to another.
//! It is text in lines of 80 characters, and the ends of the lines mean nothing: the file is
//! one run of characters. It begins with 200 characters that say what it is in five character
//! sets, then 256 characters that give, for each number of the portable character set, the
//! byte this file writes that character with, then `SPSSPORT`. After that come records, each
//! begun by one character that says what it is: the variables with their formats, labels and
//! missing values, the labels of values, the documents, and last the data, which `Z` ends.
//!
//! A whole number or a fraction is written in base 30, with the digits `0` to `9` and `A` to
//! `T`, a point, a sign, an exponent that counts powers of 30, and `/` at its end:
//! `1F.O/` is 45.8. The system-missing value is `*.`. A text is its length, so written, and
//! then its characters. A number is read as the double nearest to what is written, a tie to
//! the even one, by whole-number arithmetic alone, so that every machine reads one value.
//!
//! The variables become columns as those of a system file do, by the same code
//! ([`crate::sav_read`]): text is Str, a number an Int or a Float, a date a Date, and so on.
//! A portable file gives no measurement level, so no variable of it is a Category; one with
//! value labels keeps its codes with the labels beside them.
//!
//! The text of a file whose table writes every character as ASCII does is read as
//! Windows-1252, or with the caller's decoder, since such a file holds accented letters as
//! the machine that wrote it had them. A file from another kind of machine is read through
//! its table, character by character.
//!
//! Every length the file gives is held to the characters that are there, so a file cut at
//! any byte, or with any byte changed, is refused or read and never stops the engine.
//! Nothing here opens a file.

use crate::column::ColumnType;
use crate::dta_read::Decode;
use crate::sav_read::{
    self, Declared, Facts, Format, Gathered, LABELS_MOST, Met, Packing, Place, Read, SavError,
    Text, Variable,
};
use crate::table::Table;
use std::collections::HashMap;

/// The characters of a line.
const LINE: usize = 80;

/// The characters before the table of the character set, which say what the file is.
const SPLASH: usize = 200;

/// The characters that end the header.
const TAG: &[u8] = b"SPSSPORT";

/// How far into a file [`begins`] looks: the header is 464 characters in lines of 80.
const LOOKED_AT: usize = 4_096;

/// The longest text of the dictionary that is read. SPSS writes none longer than 255.
const TEXT_MOST: usize = 32_767;

/// The room the value labels may take, each counted once for every variable it is given
/// to: this many times the bytes of the file, or of a file of [`LABELS_LEAST`] bytes.
const LABELS_ROOM: usize = 64;
const LABELS_LEAST: usize = 65_536;

/// The longest value of a text variable.
const VALUE_MOST: usize = 255;

/// The most digits of a number that are read. SPSS writes some twelve.
pub const DIGITS_MOST: usize = 100;

/// The characters of the portable set from its number 64 to its number 186, each as ASCII
/// has it; 0 where the set has a character ASCII has not, or none.
const SET: &[u8; 123] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz .<(+\0&[]!$*);^-/|,%_>?`:#@'=\"\0\0\0\0\0\0~\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0{}\\";

// ----- the file as a run of characters -----

/// The file without its lines. A line shorter than 80 characters is filled with blanks, as
/// a program that passed the file on may have cut the blanks at its end.
struct Stream<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The characters of the line so far.
    column: usize,
    /// The byte the file writes a blank with, which fills a line that is short.
    blank: u8,
    /// What each byte of the file stands for, 0 where for nothing; `None` where every
    /// character is written as ASCII writes it, and the bytes are read as they are.
    map: Option<[u8; 256]>,
}

impl Stream<'_> {
    /// The next byte, as the file has it.
    fn raw(&mut self) -> Option<u8> {
        loop {
            let byte = *self.bytes.get(self.at)?;
            if byte != b'\r' && byte != b'\n' {
                self.at += 1;
                self.column += 1;
                return Some(byte);
            }
            if self.column < LINE {
                self.column += 1;
                return Some(self.blank);
            }
            self.at += 1;
            if byte == b'\r' && self.bytes.get(self.at) == Some(&b'\n') {
                self.at += 1;
            }
            self.column = 0;
        }
    }

    /// The next character: the byte itself, or what the file's table says it stands for,
    /// and 0 where it stands for nothing.
    fn char(&mut self, part: &'static str) -> Result<u8, SavError> {
        let byte = self.raw().ok_or(SavError::Cut(part))?;
        Ok(match &self.map {
            None => byte,
            Some(map) => map[usize::from(byte)],
        })
    }

    /// A whole number that counts something, no larger than `most`.
    fn count(&mut self, part: &'static str, most: usize) -> Result<usize, SavError> {
        let mut c = self.char(part)?;
        while c == b' ' {
            c = self.char(part)?;
        }
        let mut value = 0usize;
        let mut digits = 0;
        while let Some(digit) = digit(c) {
            value = value
                .checked_mul(30)
                .and_then(|value| value.checked_add(digit as usize))
                .filter(|value| *value <= most)
                .ok_or_else(|| {
                    SavError::Damaged(format!("{part} gives a count beyond the {most} it may"))
                })?;
            digits += 1;
            c = self.char(part)?;
        }
        if digits == 0 || c != b'/' {
            return Err(SavError::Damaged(format!(
                "{part} holds what is not a count"
            )));
        }
        Ok(value)
    }

    /// A text: its length, and then its characters.
    fn text(&mut self, part: &'static str, most: usize) -> Result<Vec<u8>, SavError> {
        let length = self.count(part, most)?;
        let mut bytes = Vec::with_capacity(length.min(256));
        for _ in 0..length {
            bytes.push(self.char(part)?);
        }
        Ok(bytes)
    }

    /// A number, or `None` for the system-missing value.
    fn number(&mut self, part: &'static str) -> Result<Option<f64>, SavError> {
        let not_a_number = || SavError::Damaged(format!("{part} holds what is not a number"));
        let mut c = self.char(part)?;
        while c == b' ' {
            c = self.char(part)?;
        }
        if c == b'*' {
            return if self.char(part)? == b'.' {
                Ok(None)
            } else {
                Err(not_a_number())
            };
        }
        let negative = c == b'-';
        if negative {
            c = self.char(part)?;
        }
        // The digits as one whole number, and how many of them stand after the point.
        let mut small = 0u64;
        let mut large: Option<Whole> = None;
        let mut digits = 0usize;
        let mut after = 0i64;
        let mut point = false;
        loop {
            if let Some(digit) = digit(c) {
                digits += 1;
                if digits > DIGITS_MOST {
                    return Err(SavError::Damaged(format!(
                        "{part} holds a number of more than {DIGITS_MOST} digits"
                    )));
                }
                match &mut large {
                    Some(whole) => whole.times_plus(30, digit),
                    // Twelve digits are below 2 to the 64, and a thirteenth may not be.
                    None if digits <= 12 => small = small * 30 + u64::from(digit),
                    None => {
                        let mut whole = Whole::of(small);
                        whole.times_plus(30, digit);
                        large = Some(whole);
                    }
                }
                after += i64::from(point);
            } else if c == b'.' && !point {
                point = true;
            } else {
                break;
            }
            c = self.char(part)?;
        }
        if digits == 0 {
            return Err(not_a_number());
        }
        let mut power = 0i64;
        if c == b'+' || c == b'-' {
            let down = c == b'-';
            let mut places = 0;
            loop {
                c = self.char(part)?;
                let Some(digit) = digit(c) else {
                    break;
                };
                places += 1;
                if places > 6 {
                    return Err(not_a_number());
                }
                power = power * 30 + i64::from(digit);
            }
            if places == 0 {
                return Err(not_a_number());
            }
            if down {
                power = -power;
            }
        }
        if c != b'/' {
            return Err(not_a_number());
        }
        let whole = large.unwrap_or_else(|| Whole::of(small));
        let value = nearest(whole, power - after).ok_or_else(|| {
            SavError::Damaged(format!("{part} holds a number beyond what a double holds"))
        })?;
        Ok(Some(if negative { -value } else { value }))
    }
}

/// A digit of base 30.
fn digit(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some(u32::from(c - b'0')),
        b'A'..=b'T' => Some(u32::from(c - b'A') + 10),
        _ => None,
    }
}

// ----- a number in base 30 as a double -----

/// A whole number of any size, its least significant 32 bits first, with no zero at its
/// top.
#[derive(Debug, Clone, Default)]
struct Whole(Vec<u32>);

impl Whole {
    fn of(value: u64) -> Whole {
        let mut limbs = vec![value as u32, (value >> 32) as u32];
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        Whole(limbs)
    }

    fn times_plus(&mut self, by: u32, plus: u32) {
        let mut carry = u64::from(plus);
        for limb in &mut self.0 {
            let value = u64::from(*limb) * u64::from(by) + carry;
            *limb = value as u32;
            carry = value >> 32;
        }
        if carry > 0 {
            self.0.push(carry as u32);
        }
    }

    /// Divide by `by`, and give what is left over.
    fn divided(&mut self, by: u32) -> u32 {
        let mut left = 0u64;
        for limb in self.0.iter_mut().rev() {
            let value = (left << 32) | u64::from(*limb);
            *limb = (value / u64::from(by)) as u32;
            left = value % u64::from(by);
        }
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        left as u32
    }

    fn shifted_left(&mut self, bits: usize) {
        if self.0.is_empty() {
            return;
        }
        let within = bits % 32;
        if within > 0 {
            let mut carry = 0u32;
            for limb in &mut self.0 {
                let value = (u64::from(*limb) << within) | u64::from(carry);
                *limb = value as u32;
                carry = (value >> 32) as u32;
            }
            if carry > 0 {
                self.0.push(carry);
            }
        }
        self.0.splice(0..0, std::iter::repeat_n(0, bits / 32));
    }

    /// The bits of the number, from its highest set one down.
    fn bits(&self) -> usize {
        match self.0.last() {
            None => 0,
            Some(top) => (self.0.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn bit(&self, at: usize) -> bool {
        self.0
            .get(at / 32)
            .is_some_and(|limb| limb >> (at % 32) & 1 == 1)
    }

    /// The highest 64 bits, the highest set bit of the number first, and whether any bit
    /// below them is set. The number is not zero.
    fn top(&self) -> (u64, bool) {
        let bits = self.bits();
        let below = bits.saturating_sub(64);
        let mut top = 0u64;
        for at in (below..bits).rev() {
            top = (top << 1) | u64::from(self.bit(at));
        }
        if bits < 64 {
            top <<= 64 - bits;
        }
        let whole_limbs = below / 32;
        let lost = self.0[..whole_limbs].iter().any(|limb| *limb != 0)
            || (!below.is_multiple_of(32)
                && self.0[whole_limbs] & ((1u32 << (below % 32)) - 1) != 0);
        (top, lost)
    }
}

/// The powers of 30 that a double holds exactly.
const THIRTY: [f64; 11] = [
    1.0,
    30.0,
    900.0,
    27_000.0,
    810_000.0,
    24_300_000.0,
    729_000_000.0,
    21_870_000_000.0,
    656_100_000_000.0,
    19_683_000_000_000.0,
    590_490_000_000_000.0,
];

/// 2 to the power `n`, for `n` from -1022 to 1023.
fn two_to(n: i64) -> f64 {
    f64::from_bits(((n + 1023) as u64) << 52)
}

/// The double nearest to `whole` times 30 to the power `power`, a tie to the even one;
/// `None` where it is beyond what a double holds. Whole-number arithmetic alone decides the
/// rounding: the one division and the one multiplication of doubles below have exact
/// operands, and IEEE 754 rounds each to the nearest.
fn nearest(mut whole: Whole, power: i64) -> Option<f64> {
    let bits = whole.bits();
    if bits == 0 {
        return Some(0.0);
    }
    if bits <= 53 && (-10..=10).contains(&power) {
        let exact = whole
            .0
            .iter()
            .rev()
            .fold(0u64, |value, limb| (value << 32) | u64::from(*limb)) as f64;
        return Some(if power < 0 {
            exact / THIRTY[power.unsigned_abs() as usize]
        } else {
            exact * THIRTY[power as usize]
        });
    }
    // 30 to the 209 is beyond the largest double, and a number of 100 digits times 30 to
    // the -330 is below half the smallest.
    if power > 208 {
        return None;
    }
    if power < -(DIGITS_MOST as i64) - 230 {
        return Some(0.0);
    }
    // The number is `whole` times 2 to the `two`, with something more where `more`.
    let mut more = false;
    let two = if power >= 0 {
        for _ in 0..power {
            whole.times_plus(15, 0);
        }
        power
    } else {
        // 15 to the k is below 2 to the 4k, so the quotient keeps 64 bits and more.
        let k = power.unsigned_abs() as usize;
        let shift = 4 * k + 64;
        whole.shifted_left(shift);
        for _ in 0..k {
            more |= whole.divided(15) != 0;
        }
        power - shift as i64
    };
    let (top, lost) = whole.top();
    more |= lost;
    // The number lies from 2 to the `exponent` up to twice that.
    let exponent = two + whole.bits() as i64 - 1;
    if exponent > 1023 {
        return None;
    }
    // The bits a double of this size keeps: 53, or fewer below the smallest normal one.
    let keep = if exponent >= -1022 {
        53
    } else {
        53 - (-1022 - exponent)
    };
    if keep < 0 {
        return Some(0.0);
    }
    let (mut kept, half, rest) = if keep == 0 {
        (0u64, top >> 63 == 1, top << 1 != 0 || more)
    } else {
        let dropped = 64 - keep as u32;
        (
            top >> dropped,
            top >> (dropped - 1) & 1 == 1,
            top & ((1u64 << (dropped - 1)) - 1) != 0 || more,
        )
    };
    if half && (rest || kept & 1 == 1) {
        kept += 1;
    }
    // `kept` times a power of two, in two steps so that neither passes what a double holds.
    let by = exponent - keep + 1;
    let first = by / 2;
    let value = kept as f64 * two_to(first) * two_to(by - first);
    value.is_finite().then_some(value)
}

/// The double nearest to the number a text writes in base 30, as a portable file writes
/// one without its `/`: for the tests of the reading.
pub fn number_of(text: &str) -> Option<f64> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(b'/');
    let mut stream = Stream {
        bytes: &bytes,
        at: 0,
        column: 0,
        blank: b' ',
        map: None,
    };
    let value = stream.number("the number").ok()??;
    (stream.at == bytes.len()).then_some(value)
}

// ----- the header -----

/// The file after its header: the characters from the first record on.
fn open(bytes: &[u8]) -> Result<Stream<'_>, SavError> {
    let mut stream = Stream {
        bytes,
        at: 0,
        column: 0,
        blank: b' ',
        map: None,
    };
    for _ in 0..SPLASH {
        stream.raw().ok_or(SavError::NotSpss)?;
    }
    let mut table = [0u8; 256];
    for slot in &mut table {
        *slot = stream.raw().ok_or(SavError::NotSpss)?;
    }
    // A character the file cannot write has the byte of the digit nought.
    let nought = table[64];
    let mut map = [0u8; 256];
    let mut as_ascii = true;
    for (at, char) in SET.iter().enumerate() {
        let byte = table[64 + at];
        if *char == 0 || (byte == nought && at != 0) {
            continue;
        }
        if map[usize::from(byte)] == 0 {
            map[usize::from(byte)] = *char;
        }
        as_ascii &= byte == *char;
    }
    // The digits and the capital letters, which every record is written with, have each a
    // byte of its own.
    let mut seen = [false; 256];
    for byte in &table[64..100] {
        if std::mem::replace(&mut seen[usize::from(*byte)], true) {
            return Err(SavError::NotSpss);
        }
    }
    stream.blank = table[126];
    stream.map = (!as_ascii).then_some(map);
    for expected in TAG {
        if stream.char("the header").ok() != Some(*expected) {
            return Err(SavError::NotSpss);
        }
    }
    Ok(stream)
}

/// Whether the bytes begin as a portable file does.
pub fn begins(bytes: &[u8]) -> bool {
    open(&bytes[..bytes.len().min(LOOKED_AT)]).is_ok()
}

/// Whether a portable file writes its characters otherwise than ASCII does, so that its
/// text is read through the table of characters it carries.
pub fn through_its_table(bytes: &[u8]) -> bool {
    open(&bytes[..bytes.len().min(LOOKED_AT)]).is_ok_and(|stream| stream.map.is_some())
}

// ----- the dictionary -----

/// A value as a record of the dictionary gives it.
enum Value {
    Number(f64),
    Text(Vec<u8>),
}

/// A variable as the dictionary gives it, its text not yet read.
struct Raw {
    width: usize,
    name: Vec<u8>,
    print: Format,
    label: Vec<u8>,
    missing: Vec<Value>,
    range: Option<(f64, f64)>,
}

/// One set of value labels and the variables it is given to.
struct Labels {
    variables: Vec<usize>,
    labels: Vec<(Value, Vec<u8>)>,
}

struct Dictionary {
    product: Vec<u8>,
    said: Option<usize>,
    weight: Option<Vec<u8>>,
    variables: Vec<Raw>,
    labels: Vec<Labels>,
    documents: usize,
}

const PART: &str = "the dictionary";

fn damaged(what: &str) -> SavError {
    SavError::Damaged(what.to_owned())
}

/// A value of a variable of this width: a number, or a text.
fn value(stream: &mut Stream<'_>, width: usize) -> Result<Value, SavError> {
    if width == 0 {
        stream.number(PART)?.map(Value::Number).ok_or_else(|| {
            damaged("the dictionary gives the system-missing value where a value stands")
        })
    } else {
        Ok(Value::Text(stream.text(PART, VALUE_MOST)?))
    }
}

/// The records from the header to the data.
fn dictionary(stream: &mut Stream<'_>) -> Result<Dictionary, SavError> {
    // The version of the format, and the day and the time the file was written.
    if stream.char(PART)? != b'A' {
        return Err(damaged(
            "the dictionary does not begin with the version of the format",
        ));
    }
    stream.text(PART, TEXT_MOST)?;
    stream.text(PART, TEXT_MOST)?;
    let mut d = Dictionary {
        product: Vec::new(),
        said: None,
        weight: None,
        variables: Vec::new(),
        labels: Vec::new(),
        documents: 0,
    };
    // The names of the variables so far, as the file writes them.
    let mut named: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut given = 0usize;
    // The bytes of the value labels, each counted once for every variable it is given to.
    let mut room = 0usize;
    loop {
        let kind = stream.char(PART)?;
        let last = |d: &mut Dictionary| {
            d.variables
                .len()
                .checked_sub(1)
                .ok_or_else(|| damaged("the dictionary describes a variable before it has one"))
        };
        match kind {
            b'1' => d.product = stream.text(PART, TEXT_MOST)?,
            // The author and the product within the product.
            b'2' | b'3' => {
                stream.text(PART, TEXT_MOST)?;
            }
            b'4' => d.said = Some(stream.count(PART, usize::MAX / 30)?),
            // The digits its numbers are written to.
            b'5' => {
                stream.count(PART, usize::MAX / 30)?;
            }
            b'6' => d.weight = Some(stream.text(PART, TEXT_MOST)?),
            b'7' => {
                let width = stream.count(PART, VALUE_MOST)?;
                let name = stream.text(PART, TEXT_MOST)?;
                let mut formats = [0u8; 6];
                for part in &mut formats {
                    *part = stream.count(PART, 255)? as u8;
                }
                named.entry(name.clone()).or_insert(d.variables.len());
                d.variables.push(Raw {
                    width,
                    name,
                    print: Format {
                        kind: formats[0],
                        width: formats[1],
                        decimals: formats[2],
                    },
                    label: Vec::new(),
                    missing: Vec::new(),
                    range: None,
                });
            }
            // SPSS lets a variable declare three values missing, or a range and one value.
            b'8' => {
                let at = last(&mut d)?;
                let value = value(stream, d.variables[at].width)?;
                let variable = &mut d.variables[at];
                variable.missing.push(value);
                if variable.missing.len() > if variable.range.is_some() { 1 } else { 3 } {
                    return Err(damaged(
                        "a variable declares its missing values in a way there is not",
                    ));
                }
            }
            // A range of missing values: up to a number, from a number, or between two.
            b'9' | b'A' | b'B' => {
                let at = last(&mut d)?;
                let variable = &mut d.variables[at];
                if variable.width != 0 || variable.range.is_some() || variable.missing.len() > 1 {
                    return Err(damaged(
                        "a variable declares its missing values in a way there is not",
                    ));
                }
                let mut end = || match value(stream, 0)? {
                    Value::Number(number) => Ok(number),
                    Value::Text(_) => unreachable!("a value of no width is a number"),
                };
                variable.range = Some(match kind {
                    b'9' => (f64::NEG_INFINITY, end()?),
                    b'A' => (end()?, f64::INFINITY),
                    _ => (end()?, end()?),
                });
            }
            b'C' => {
                let at = last(&mut d)?;
                d.variables[at].label = stream.text(PART, TEXT_MOST)?;
            }
            b'D' => {
                let count = stream.count(PART, usize::MAX / 30)?;
                let mut variables = Vec::new();
                let mut seen = std::collections::HashSet::new();
                let mut width = None;
                for _ in 0..count {
                    let name = stream.text(PART, TEXT_MOST)?;
                    // A name that is no variable's is passed over.
                    let Some(&at) = named.get(&name) else {
                        continue;
                    };
                    let text = d.variables[at].width != 0;
                    if *width.get_or_insert(text) != text {
                        return Err(damaged(
                            "one set of value labels is given to a number and to a text",
                        ));
                    }
                    if seen.insert(at) {
                        variables.push(at);
                    }
                }
                let Some(text) = width else {
                    return Err(damaged(
                        "a set of value labels names no variable of the file",
                    ));
                };
                let count = stream.count(PART, usize::MAX / 30)?;
                let mut labels = Vec::new();
                for _ in 0..count {
                    let value = value(stream, usize::from(text))?;
                    let label = stream.text(PART, TEXT_MOST)?;
                    room = room.saturating_add(label.len().saturating_mul(variables.len()));
                    labels.push((value, label));
                }
                // One set may be given to many variables, and each keeps the labels for
                // itself, so a small file could ask for a great deal of memory.
                if room / LABELS_ROOM > stream.bytes.len().max(LABELS_LEAST) {
                    return Err(SavError::Unread(
                        "whose value labels, each given to many variables, take many times the room of the file",
                    ));
                }
                given = given.saturating_add(labels.len().saturating_mul(variables.len()));
                if given > LABELS_MOST {
                    return Err(SavError::Unread(
                        "with more than two million value labels over its variables",
                    ));
                }
                d.labels.push(Labels { variables, labels });
            }
            b'E' => {
                let lines = stream.count(PART, usize::MAX / 30)?;
                for _ in 0..lines {
                    stream.text(PART, TEXT_MOST)?;
                }
                d.documents = d.documents.saturating_add(lines);
            }
            b'F' => break,
            other => {
                return Err(SavError::Damaged(format!(
                    "the dictionary holds a record of a kind there is not, {other}"
                )));
            }
        }
    }
    if d.said.is_some_and(|said| said != d.variables.len()) {
        return Err(damaged(
            "the dictionary does not hold as many variables as it says",
        ));
    }
    Ok(d)
}

// ----- the reading -----

/// A text of the file: read through its table where it has one of its own, and otherwise
/// as Windows-1252 or by the caller's decoder.
fn read_text(
    stream: &Stream<'_>,
    text: &Text<'_>,
    bytes: &[u8],
    place: impl FnOnce() -> Place,
) -> Result<String, SavError> {
    if stream.map.is_none() {
        return text.read(bytes, place);
    }
    // The table gives ASCII, and 0 for a byte it has no character for.
    if bytes.contains(&0) {
        return Err(SavError::Text(place()));
    }
    Ok(bytes.iter().map(|byte| char::from(*byte)).collect())
}

/// A file read: its table, and what the reading met. `decode` reads the file's text where
/// the caller names its encoding; without it the text is read as Windows-1252.
pub fn read(bytes: &[u8], decode: Option<Decode<'_>>) -> Result<Read, SavError> {
    let mut stream = open(bytes)?;
    let d = dictionary(&mut stream)?;
    let text = Text {
        decode,
        utf8: false,
    };
    // The variables, their text read.
    let mut variables = Vec::with_capacity(d.variables.len());
    let mut names = std::collections::HashSet::new();
    for (at, raw) in d.variables.iter().enumerate() {
        let name = read_text(&stream, &text, sav_read::unpadded(&raw.name), || {
            Place::Name(at)
        })?;
        if !names.insert(name.clone()) {
            return Err(SavError::RepeatedName(name));
        }
        let label = read_text(&stream, &text, sav_read::unpadded(&raw.label), || {
            Place::Label(name.clone())
        })?;
        let declared = if raw.width == 0 {
            let values: Vec<f64> = raw
                .missing
                .iter()
                .filter_map(|value| match value {
                    Value::Number(number) => Some(*number),
                    Value::Text(_) => None,
                })
                .collect();
            if values.is_empty() && raw.range.is_none() {
                Declared::Nothing
            } else {
                Declared::Numbers {
                    values,
                    range: raw.range,
                }
            }
        } else if raw.missing.is_empty() {
            Declared::Nothing
        } else {
            let mut texts = Vec::new();
            for value in &raw.missing {
                if let Value::Text(code) = value {
                    texts.push(read_text(&stream, &text, sav_read::unpadded(code), || {
                        Place::MissingCode(name.clone())
                    })?);
                }
            }
            Declared::Texts(texts)
        };
        variables.push(Variable {
            name,
            label,
            width: raw.width,
            pieces: Vec::new(),
            print: raw.print,
            declared,
            measure: 0,
            number_labels: Vec::new(),
            text_labels: Vec::new(),
        });
    }
    drop(names);
    for set in &d.labels {
        // A set that names only names that are no variable's is refused above.
        let first = variables[set.variables[0]].name.clone();
        for (value, label) in &set.labels {
            let label = read_text(&stream, &text, label, || Place::ValueLabel(first.clone()))?;
            match value {
                Value::Number(number) => {
                    for at in &set.variables {
                        variables[*at].number_labels.push((*number, label.clone()));
                    }
                }
                Value::Text(code) => {
                    let code = read_text(&stream, &text, sav_read::unpadded(code), || {
                        Place::ValueLabel(first.clone())
                    })?;
                    for at in &set.variables {
                        variables[*at]
                            .text_labels
                            .push((code.clone(), label.clone()));
                    }
                }
            }
        }
    }
    for variable in &mut variables {
        variable
            .number_labels
            .sort_by(|(a, _), (b, _)| a.total_cmp(b));
        variable.number_labels.dedup_by(|(a, _), (b, _)| a == b);
        variable.text_labels.sort_by(|(a, _), (b, _)| a.cmp(b));
        variable.text_labels.dedup_by(|(a, _), (b, _)| a == b);
    }

    // The data: the cases one after another, until `Z`, which no value begins with.
    const DATA: &str = "the data";
    let mut met = vec![Met::default(); variables.len()];
    let mut gathered: Vec<Gathered> = variables
        .iter()
        .map(|variable| {
            if variable.width == 0 {
                Gathered::Numbers(Vec::new())
            } else {
                Gathered::Texts {
                    all: String::new(),
                    ends: vec![0],
                    missing: Vec::new(),
                }
            }
        })
        .collect();
    let mut rows = 0usize;
    loop {
        let (at, column) = (stream.at, stream.column);
        if stream.char(DATA)? == b'Z' {
            break;
        }
        if variables.is_empty() {
            return Err(damaged("the file holds data and no variable"));
        }
        (stream.at, stream.column) = (at, column);
        for ((variable, gathered), met) in variables.iter().zip(&mut gathered).zip(&mut met) {
            match gathered {
                Gathered::Numbers(values) => {
                    let mut number = stream.number(DATA)?.unwrap_or(f64::NAN);
                    if variable.declared.number(number) {
                        met.declared_missing += 1;
                        number = f64::NAN;
                    }
                    values.push(number);
                }
                Gathered::Texts { all, ends, missing } => {
                    let value = stream.text(DATA, VALUE_MOST)?;
                    let read = read_text(&stream, &text, sav_read::unpadded(&value), || {
                        Place::Value {
                            column: variable.name.clone(),
                            row: rows,
                        }
                    })?;
                    if variable.declared.text(&read) {
                        met.declared_missing += 1;
                        missing.push(rows);
                    } else {
                        all.push_str(&read);
                    }
                    ends.push(all.len() as i64);
                }
            }
        }
        rows += 1;
    }

    let weight = match &d.weight {
        None => None,
        Some(name) => {
            let name = read_text(&stream, &text, sav_read::unpadded(name), || Place::Name(0))?;
            variables
                .iter()
                .any(|variable| variable.name == name && variable.width == 0)
                .then_some(name)
        }
    };
    let mut columns = Vec::with_capacity(variables.len());
    for ((variable, gathered), met) in variables.iter().zip(gathered).zip(&mut met) {
        columns.push((
            variable.name.clone(),
            sav_read::column(variable, gathered, (f64::NEG_INFINITY, f64::INFINITY), met),
        ));
    }
    let table = Table::new(columns)
        .map_err(|_| damaged("the variables of the file do not make a table"))?;
    Ok(Read {
        table,
        facts: Facts {
            product: read_text(&stream, &text, sav_read::unpadded(&d.product), || {
                Place::FileLabel
            })?,
            label: String::new(),
            packing: Packing::Portable,
            big_endian: false,
            encoding: None,
            documents: d.documents,
            weight,
            met,
        },
    })
}

/// The columns of a file and their types. A number is an Int where every value is whole, so
/// the data are read to say which.
pub fn schema(
    bytes: &[u8],
    decode: Option<Decode<'_>>,
) -> Result<Vec<(String, ColumnType)>, SavError> {
    let read = read(bytes, decode)?;
    Ok(read
        .table
        .columns()
        .map(|(name, column)| (name.to_owned(), column.ty()))
        .collect())
}
