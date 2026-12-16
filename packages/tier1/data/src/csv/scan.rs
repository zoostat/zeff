//! The records and fields of a delimited file, from its bytes (Language Reference, section
//! 3.8, "CSV reading").
//!
//! One walk over the bytes, by the rules the reader has always had: a field is quoted only when
//! it starts with the quote character; a doubled quote inside it is one quote; text after the
//! closing quote is kept; a line ends at `\n` or `\r\n`, and a lone `\r` is data; a delimiter
//! at the end of a line ends an empty last field; a line with nothing on it but white space is
//! no record. Each field is handed to the caller as it is found, as a slice of the file where
//! that can be done, so that no field is copied merely to be looked at (open decision #339,
//! cause 1).
//!
//! The walk can start at the start of any record and stop at the first record that starts at
//! or after a given byte, which is how the file is cut into chunks (open decision #51): where
//! a record starts is settled by the bytes before it, quoted line breaks included, and by
//! nothing else.

/// The bytes being read, after the byte-order mark and the skipped lines, with what the walk
/// needs to know about them.
pub(super) struct Input<'a> {
    bytes: &'a [u8],
    /// The same bytes as text, when the whole is valid UTF-8 and the delimiter and the quote
    /// are ASCII. No byte of a multi-byte character is ASCII, so every field is then a slice
    /// of this text, valid without a check of its own.
    text: Option<&'a str>,
    delim: u8,
    quote: Option<u8>,
    /// The bytes that may end an unquoted field: the delimiter, `\n` and `\r`.
    ends: [bool; 256],
}

impl<'a> Input<'a> {
    pub(super) fn new(bytes: &'a [u8], delim: u8, quote: Option<u8>) -> Input<'a> {
        let text = if delim.is_ascii() && quote.is_none_or(|q| q.is_ascii()) {
            std::str::from_utf8(bytes).ok()
        } else {
            None
        };
        let mut ends = [false; 256];
        for b in [delim, b'\n', b'\r'] {
            ends[usize::from(b)] = true;
        }
        Input {
            bytes,
            text,
            delim,
            quote,
            ends,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// The bytes from `from` to `to` as text, or `None` when they are not valid UTF-8.
    #[inline]
    fn slice(&self, from: usize, to: usize) -> Option<&'a str> {
        match self.text.and_then(|text| text.get(from..to)) {
            Some(field) => Some(field),
            None => std::str::from_utf8(&self.bytes[from..to]).ok(),
        }
    }
}

/// Why the walk cannot go on. Either ends the reading of the file, whatever else is wrong with
/// it, and the first in the file is the one reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fatal {
    /// A field is not valid UTF-8.
    NotUtf8,
    /// A quote is opened and never closed.
    UnclosedQuote,
}

/// Where a walk ended.
pub(super) struct Scanned {
    /// The byte after the last record read: the start of the next record, or the end of the
    /// bytes.
    pub(super) end: usize,
    /// How many lines of the file the walk passed, blank lines and the line breaks inside
    /// quotes included.
    pub(super) lines: usize,
    /// What stopped it, and the line its record began on, counted from the walk's first line
    /// as line 0.
    pub(super) fatal: Option<(Fatal, usize)>,
}

/// What a walk hands its records to.
pub(super) trait Records {
    /// A field of the record being read: its 0-based position, its text without the quotes
    /// around it, and the line the record began on, counted from the walk's first line as
    /// line 0.
    fn field(&mut self, at: usize, raw: &str, line: usize);

    /// The end of a record: how many fields it had and the line it began on. `false` stops
    /// the walk after this record.
    fn end(&mut self, fields: usize, line: usize) -> bool;

    /// A line with nothing on it but white space, which is no record.
    fn blank(&mut self) {}
}

/// White space among the ASCII characters, as `str::trim` takes it.
#[inline]
pub(super) fn ascii_space(b: u8) -> bool {
    b == b' ' || (0x09..=0x0D).contains(&b)
}

/// Whether a line's only field is nothing but white space. A quoted empty value, `""`, is a
/// value, and the caller does not ask about it.
#[inline]
fn is_blank(raw: &str) -> bool {
    match raw.as_bytes().first() {
        None => true,
        Some(&b) if b.is_ascii() && !ascii_space(b) => false,
        Some(_) => raw.trim().is_empty(),
    }
}

/// Walk the records from `start`, which is the start of a record, to the first record that
/// starts at or after `limit`, or to the end of the bytes.
pub(super) fn scan<R: Records>(
    input: &Input<'_>,
    start: usize,
    limit: usize,
    records: &mut R,
) -> Scanned {
    let bytes = input.bytes;
    let n = bytes.len();
    let delim = input.delim;
    let quote = input.quote;
    let at_line_end = |i: usize| {
        i >= n || bytes[i] == b'\n' || (bytes[i] == b'\r' && i + 1 < n && bytes[i + 1] == b'\n')
    };
    // Where a quoted field is put together when it is not one slice of the file: one with a
    // doubled quote in it, or with text after its closing quote.
    let mut joined: Vec<u8> = Vec::new();
    let mut i = start;
    let mut line = 0usize;
    while i < n && i < limit {
        let start_line = line;
        let mut fields = 0usize;
        let mut blank = false;
        let mut saw_quote = false;
        loop {
            let from;
            let to;
            let mut pieced = false;
            if i < n && quote == Some(bytes[i]) {
                let q = bytes[i];
                saw_quote = true;
                i += 1;
                from = i;
                let mut piece = i;
                joined.clear();
                loop {
                    if i >= n {
                        return Scanned {
                            end: n,
                            lines: line,
                            fatal: Some((Fatal::UnclosedQuote, start_line)),
                        };
                    }
                    let b = bytes[i];
                    if b == q {
                        if i + 1 < n && bytes[i + 1] == q {
                            // The text so far and one of the two quotes.
                            joined.extend_from_slice(&bytes[piece..=i]);
                            pieced = true;
                            i += 2;
                            piece = i;
                            continue;
                        }
                        break;
                    }
                    if b == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
                to = i;
                i += 1;
                // Text after the closing quote is kept, as most readers keep it.
                let after = i;
                while i < n && bytes[i] != delim && !at_line_end(i) {
                    i += 1;
                }
                if pieced || i > after {
                    joined.extend_from_slice(&bytes[piece..to]);
                    joined.extend_from_slice(&bytes[after..i]);
                    pieced = true;
                }
            } else {
                from = i;
                while i < n {
                    let b = bytes[i];
                    if input.ends[usize::from(b)] && (b == delim || at_line_end(i)) {
                        break;
                    }
                    i += 1;
                }
                to = i;
            }
            let field = if pieced {
                std::str::from_utf8(&joined).ok()
            } else {
                input.slice(from, to)
            };
            let Some(raw) = field else {
                return Scanned {
                    end: i,
                    lines: line,
                    fatal: Some((Fatal::NotUtf8, start_line)),
                };
            };
            if i < n && bytes[i] == delim {
                records.field(fields, raw, start_line);
                fields += 1;
                i += 1;
                if i >= n || at_line_end(i) {
                    // A delimiter at the end of the line ends an empty last field.
                    records.field(fields, "", start_line);
                    fields += 1;
                    break;
                }
                continue;
            }
            if fields == 0 && !saw_quote && is_blank(raw) {
                blank = true;
            } else {
                records.field(fields, raw, start_line);
                fields += 1;
            }
            break;
        }
        if i < n && bytes[i] == b'\r' {
            i += 1;
        }
        if i < n && bytes[i] == b'\n' {
            i += 1;
        }
        line += 1;
        if blank {
            records.blank();
        } else if !records.end(fields, start_line) {
            break;
        }
    }
    Scanned {
        end: i,
        lines: line,
        fatal: None,
    }
}
