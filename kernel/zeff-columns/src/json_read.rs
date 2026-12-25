//! JSON files read (Language Reference, section 6.1; release 0.11.0, step 23; open decision
//! #413).
//!
//! A JSON file holds a table as an array of objects, one object for each row, or as JSON
//! Lines, one object on each line. A file of more than one value is JSON Lines, whatever it
//! is called. A file of one value is a JSON file, unless it is named as JSON Lines and the
//! value is an object, which is then the one record of a file of one line ([`Ask::lines`];
//! open decision #450). `records:` names the array where it lies inside an object,
//! as `data.items`. Each key of a record is a variable. An object inside a record gives a
//! variable for each of its keys, named by the path to it (`address.city`), and an array
//! inside a record is kept as a list in its row, a column of lists that `unnest` opens from
//! release 1.1.
//!
//! The type of a variable is the one its values have in the file. Whole numbers written
//! without a point or an exponent are Int while every one fits, other numbers are Float, true
//! and false are Bool, and text is Str. A variable whose values are of more than one kind is
//! read as Str, each value as the file writes it. `null`, and a key a record leaves out, are
//! `NA`.
//!
//! A number of JSON is text, with as many digits as its writer chose, and a Float holds
//! about seventeen of them. So a variable that `types:` declares `Str` or `Int` is read from
//! that text and never through a Float ([`Declared`]; release 0.11.0, step 55a3): an
//! identifier of twenty digits declared `Str` keeps every one, and `9007199254740993`
//! declared `Int` beside `1.0` keeps its last.
//!
//! The parser is written here, to the grammar of RFC 8259 and no further: no comments, no
//! `NaN`, no trailing commas, no half of a character in a `\u` escape. A number is parsed by
//! the standard library's correctly rounded conversion, so the same text gives the same
//! double on every target. Nesting deeper than [`DEEPEST`] levels is refused, so that no file
//! can exhaust the stack.

use crate::{Column, Table};
use std::collections::{HashMap, HashSet};

/// The deepest nesting of arrays and objects read.
pub const DEEPEST: usize = 256;

/// What a reading asks beyond the file: the path to the array of records, the texts read
/// as missing (`na_values:`), and whether the file is named as JSON Lines.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub records: Option<String>,
    pub na: Vec<String>,
    /// Whether the file is named as JSON Lines, by its extension or by `format:`. The name
    /// matters to a file of one value alone: an object there is the one record of a file of
    /// one line, where under another name it is an object that holds no records (open
    /// decision #450; release 0.11.0, step 55a5). Until then such a file was refused, one
    /// row of a frame written as JSON Lines by another program among them.
    pub lines: bool,
}

/// Why a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// Not JSON at a place, by its line and column from 1, with what is wrong there.
    Damaged {
        line: usize,
        column: usize,
        what: String,
    },
    /// Arrays and objects nested deeper than [`DEEPEST`] levels, from the place given.
    TooDeep { line: usize, column: usize },
    /// The file holds nothing but white space.
    Nothing,
    /// The one value of the file is not an array of records: what it is, and, where it is an
    /// object, the paths to the arrays of records inside it, in the order of the file.
    NoRecords {
        holds: &'static str,
        arrays: Vec<String>,
    },
    /// `records:` names a key that is not there: the path read so far, the key, and the keys
    /// the object there has.
    NoKey {
        path: String,
        key: String,
        keys: Vec<String>,
    },
    /// `records:` leads to a value that is not an array.
    NotArray { path: String, holds: &'static str },
    /// A record that is not an object: its number from 1, the line it begins on, and what it
    /// is.
    NotRecord {
        record: usize,
        line: usize,
        holds: &'static str,
        lines: bool,
    },
    /// `records:` given for a file of JSON Lines.
    LinesWithPath,
    /// A record that gives one key twice.
    RepeatedKey { record: usize, key: String },
    /// A record that gives two values one name: the key `a.b`, and `b` inside `a`.
    RepeatedName { record: usize, name: String },
}

/// What the reading met, for the notes of `import`. Columns are named by their position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The number of records, which is the number of rows.
    pub records: usize,
    /// Whether the file is JSON Lines, a record on each line.
    pub lines: bool,
    /// The path `records:` gave, where it gave one.
    pub path: Option<String>,
    /// The arrays of records inside the one record of a file of JSON Lines of one line, by
    /// their paths, at most five. Such a file may be an object that holds the records
    /// under a name of JSON Lines, and `records:` then reads them.
    pub inside: Vec<String>,
    /// The variables that come from an object inside the records.
    pub nested: Vec<usize>,
    /// Variables of values of more than one kind, read as Str.
    pub mixed: Vec<usize>,
    /// Variables of lists, with the type of what each list holds.
    pub lists: Vec<(usize, &'static str)>,
    /// Lists whose items are of more than one kind, each item kept as text.
    pub mixed_lists: Vec<usize>,
    /// Single values in a variable of lists, each kept as a list of one: the variable and
    /// how many.
    pub single_in_lists: Vec<(usize, usize)>,
    /// Whole numbers beyond an Int, which make their variable Float.
    pub wide: Vec<usize>,
    /// Numbers beyond the largest Float, read as `Inf`: the variable and how many.
    pub beyond: Vec<(usize, usize)>,
    /// Values read as `NA` by `na_values:`: the variable and how many.
    pub na_cells: Vec<(usize, usize)>,
    /// Variables that hold a value in some records where others hold an object: the value
    /// is kept under the key, and the object's fields under their paths.
    pub both: Vec<usize>,
    /// A variable declared whole whose numbers are not all whole numbers an Int holds: the
    /// first that is not.
    pub not_whole: Vec<NotWhole>,
}

/// A number, in a variable declared whole, that is not a whole number an Int holds: the
/// variable, the row from 0, the number as the file writes it, and whether it is a whole
/// number beyond an Int, where otherwise it is no whole number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotWhole {
    pub at: usize,
    pub row: usize,
    pub written: String,
    pub beyond: bool,
}

/// How `types:` declares a variable, where the declaration changes how the file's numbers
/// are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declared {
    /// `Str`: each value as the file writes it, a number with every digit it has.
    Text,
    /// `Int`: each number the whole number its digits name, with no Float between.
    Whole,
}

/// A file read: the table, with the names as the file gives them, and what was met.
#[derive(Debug, Clone)]
pub struct Read {
    pub table: Table,
    pub facts: Facts,
}

/// A JSON value as parsed. A number keeps the text the file writes, which says whether it is
/// whole and is parsed once its column's type is known.
#[derive(Debug, Clone)]
enum J<'a> {
    Null,
    Bool(bool),
    Num(&'a str),
    Str(String),
    Arr(Vec<J<'a>>),
    Obj(Vec<(String, J<'a>)>),
}

impl J<'_> {
    fn holds(&self) -> &'static str {
        match self {
            J::Null => "null",
            J::Bool(_) => "true or false",
            J::Num(_) => "a number",
            J::Str(_) => "text",
            J::Arr(_) => "an array",
            J::Obj(_) => "an object",
        }
    }
}

/// The line and column, from 1, of a byte of the text.
fn place(text: &str, at: usize) -> (usize, usize) {
    let at = at.min(text.len());
    let before = &text.as_bytes()[..at];
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |p| p + 1);
    let column = text[start..at].chars().count() + 1;
    (line, column)
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Parser<'a> {
        Parser {
            text,
            bytes: text.as_bytes(),
            at: 0,
            depth: 0,
        }
    }

    fn damaged(&self, at: usize, what: impl Into<String>) -> JsonError {
        let (line, column) = place(self.text, at);
        JsonError::Damaged {
            line,
            column,
            what: what.into(),
        }
    }

    /// What stands at the place, as a message names it.
    fn found(&self) -> String {
        match self.text[self.at..].chars().next() {
            None => "the end of the file".to_string(),
            Some(c) if c.is_control() => format!("the character U+{:04X}", c as u32),
            Some(c) => format!("`{c}`"),
        }
    }

    /// Skip white space, and say whether it held a line break.
    fn space(&mut self) -> bool {
        let mut broke = false;
        while let Some(&b) = self.bytes.get(self.at) {
            match b {
                b' ' | b'\t' | b'\r' => {}
                b'\n' => broke = true,
                _ => break,
            }
            self.at += 1;
        }
        broke
    }

    fn value(&mut self) -> Result<J<'a>, JsonError> {
        self.space();
        match self.bytes.get(self.at) {
            None => Err(self.damaged(self.at, "the file ends where a value should be")),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(J::Str),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.word("true", J::Bool(true)),
            Some(b'f') => self.word("false", J::Bool(false)),
            Some(b'n') => self.word("null", J::Null),
            Some(_) => {
                // A word some writers use that JSON does not have, named as it is.
                let rest = &self.text[self.at..];
                let word: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if word.is_empty() {
                    Err(self.damaged(
                        self.at,
                        format!("a value is wanted, and {} stands there", self.found()),
                    ))
                } else {
                    Err(self.damaged(
                        self.at,
                        format!("`{word}` is not a value of JSON, which has numbers, text, true, false and null"),
                    ))
                }
            }
        }
    }

    fn word(&mut self, word: &'static str, value: J<'a>) -> Result<J<'a>, JsonError> {
        if self.text[self.at..].starts_with(word) {
            self.at += word.len();
            Ok(value)
        } else {
            let found: String = self.text[self.at..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            Err(self.damaged(
                self.at,
                format!("`{found}` is not a value of JSON, which has numbers, text, true, false and null"),
            ))
        }
    }

    fn deeper(&mut self) -> Result<(), JsonError> {
        self.depth += 1;
        if self.depth > DEEPEST {
            let (line, column) = place(self.text, self.at);
            return Err(JsonError::TooDeep { line, column });
        }
        Ok(())
    }

    fn array(&mut self) -> Result<J<'a>, JsonError> {
        self.deeper()?;
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.bytes.get(self.at) == Some(&b']') {
            self.at += 1;
            self.depth -= 1;
            return Ok(J::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.space();
            match self.bytes.get(self.at) {
                Some(b',') => {
                    self.at += 1;
                    self.space();
                    if self.bytes.get(self.at) == Some(&b']') {
                        return Err(self.damaged(
                            self.at,
                            "a comma stands before `]`, where JSON wants another value",
                        ));
                    }
                }
                Some(b']') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(J::Arr(items));
                }
                None => {
                    return Err(self.damaged(self.at, "the file ends inside an array"));
                }
                Some(_) => {
                    return Err(self.damaged(
                        self.at,
                        format!(
                            "`,` or `]` is wanted after an item of an array, and {} stands there",
                            self.found()
                        ),
                    ));
                }
            }
        }
    }

    fn object(&mut self) -> Result<J<'a>, JsonError> {
        self.deeper()?;
        self.at += 1;
        let mut fields = Vec::new();
        self.space();
        if self.bytes.get(self.at) == Some(&b'}') {
            self.at += 1;
            self.depth -= 1;
            return Ok(J::Obj(fields));
        }
        loop {
            self.space();
            match self.bytes.get(self.at) {
                Some(b'"') => {}
                None => return Err(self.damaged(self.at, "the file ends inside an object")),
                Some(_) => {
                    return Err(self.damaged(
                        self.at,
                        format!(
                            "a key in double quotes is wanted, and {} stands there",
                            self.found()
                        ),
                    ));
                }
            }
            let key = self.string()?;
            self.space();
            match self.bytes.get(self.at) {
                Some(b':') => self.at += 1,
                None => return Err(self.damaged(self.at, "the file ends inside an object")),
                Some(_) => {
                    return Err(self.damaged(
                        self.at,
                        format!(
                            "`:` is wanted after the key `{key}`, and {} stands there",
                            self.found()
                        ),
                    ));
                }
            }
            let value = self.value()?;
            fields.push((key, value));
            self.space();
            match self.bytes.get(self.at) {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(J::Obj(fields));
                }
                None => return Err(self.damaged(self.at, "the file ends inside an object")),
                Some(_) => {
                    return Err(self.damaged(
                        self.at,
                        format!(
                            "`,` or `}}` is wanted after a value of an object, and {} stands there",
                            self.found()
                        ),
                    ));
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let digits = self
            .bytes
            .get(self.at..self.at + 4)
            .ok_or_else(|| self.damaged(self.at, "the file ends inside an escape `\\u`"))?;
        let mut value = 0u32;
        for &d in digits {
            let digit = (d as char).to_digit(16).ok_or_else(|| {
                self.damaged(
                    self.at,
                    "an escape `\\u` is followed by four hexadecimal digits",
                )
            })?;
            value = value * 16 + digit;
        }
        self.at += 4;
        Ok(value)
    }

    fn string(&mut self) -> Result<String, JsonError> {
        let open = self.at;
        self.at += 1;
        let mut out = String::new();
        loop {
            // The plain run up to the next quote, backslash or control character.
            let start = self.at;
            while let Some(&b) = self.bytes.get(self.at) {
                if b == b'"' || b == b'\\' || b < 0x20 {
                    break;
                }
                self.at += 1;
            }
            out.push_str(&self.text[start..self.at]);
            match self.bytes.get(self.at) {
                None => {
                    return Err(
                        self.damaged(open, "the file ends inside text that this quote opens")
                    );
                }
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    let escape_at = self.at;
                    self.at += 1;
                    let Some(&e) = self.bytes.get(self.at) else {
                        return Err(self.damaged(escape_at, "the file ends inside an escape"));
                    };
                    self.at += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&first) {
                                // The first half of a character beyond the first 65,536, which
                                // the second half must follow.
                                if self.bytes.get(self.at..self.at + 2) != Some(b"\\u") {
                                    return Err(self.damaged(
                                        escape_at,
                                        "an escape `\\u` holds the first half of a character, and the second half does not follow",
                                    ));
                                }
                                self.at += 2;
                                let second = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&second) {
                                    return Err(self.damaged(
                                        escape_at,
                                        "an escape `\\u` holds the first half of a character, and the second half does not follow",
                                    ));
                                }
                                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                            } else if (0xDC00..0xE000).contains(&first) {
                                return Err(self.damaged(
                                    escape_at,
                                    "an escape `\\u` holds the second half of a character without the first",
                                ));
                            } else {
                                first
                            };
                            out.push(char::from_u32(code).expect("a scalar value"));
                        }
                        _ => {
                            let shown = self.text[self.at - 1..]
                                .chars()
                                .next()
                                .map_or(String::new(), |c| c.to_string());
                            return Err(self.damaged(
                                escape_at,
                                format!("`\\{shown}` is not an escape of JSON"),
                            ));
                        }
                    }
                }
                Some(&b) => {
                    return Err(self.damaged(
                        self.at,
                        format!(
                            "text holds the control character U+{b:04X}, which JSON writes as an escape"
                        ),
                    ));
                }
            }
        }
    }

    fn number(&mut self) -> Result<J<'a>, JsonError> {
        let start = self.at;
        let digits = |p: &mut Parser<'a>| {
            let from = p.at;
            while p.bytes.get(p.at).is_some_and(u8::is_ascii_digit) {
                p.at += 1;
            }
            p.at - from
        };
        if self.bytes.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        let first = self.at;
        let whole = digits(self);
        if whole == 0 {
            return Err(self.damaged(start, "a number has no digits after its minus sign"));
        }
        if whole > 1 && self.bytes[first] == b'0' {
            return Err(self.damaged(
                start,
                "a number begins with 0 and another digit, which JSON does not write",
            ));
        }
        if self.bytes.get(self.at) == Some(&b'.') {
            self.at += 1;
            if digits(self) == 0 {
                return Err(self.damaged(start, "a number has no digits after its point"));
            }
        }
        if matches!(self.bytes.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.bytes.get(self.at), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if digits(self) == 0 {
                return Err(self.damaged(start, "a number has no digits in its exponent"));
            }
        }
        Ok(J::Num(&self.text[start..self.at]))
    }
}

/// Every value of the text: one for a JSON file, one for each line of a file of JSON Lines,
/// each with the byte it begins at. Two values must stand on different lines.
fn values(text: &str) -> Result<Vec<(J<'_>, usize)>, JsonError> {
    let mut parser = Parser::new(text);
    let mut out = Vec::new();
    parser.space();
    while parser.at < text.len() {
        let begins = parser.at;
        out.push((parser.value()?, begins));
        let broke = parser.space();
        if parser.at < text.len() && !broke {
            return Err(parser.damaged(
                parser.at,
                format!(
                    "a value has ended, and {} follows it on the same line",
                    parser.found()
                ),
            ));
        }
    }
    Ok(out)
}

/// The paths to the arrays of records inside an object, in the order of the file, at most
/// five.
fn arrays_of_records(value: &J<'_>, prefix: &str, out: &mut Vec<String>) {
    if out.len() >= 5 {
        return;
    }
    if let J::Obj(fields) = value {
        for (key, inner) in fields {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            match inner {
                J::Arr(items)
                    if !items.is_empty() && items.iter().all(|i| matches!(i, J::Obj(_))) =>
                {
                    if out.len() < 5 {
                        out.push(path);
                    }
                }
                J::Obj(_) => arrays_of_records(inner, &path, out),
                _ => {}
            }
        }
    }
}

/// The records of the file, each with the byte it begins at where it is a line of its own.
fn records<'a>(
    text: &'a str,
    ask: &Ask,
    facts: &mut Facts,
) -> Result<Vec<(J<'a>, Option<usize>)>, JsonError> {
    let mut all = values(text)?;
    if all.is_empty() {
        return Err(JsonError::Nothing);
    }
    if all.len() > 1 {
        if ask.records.is_some() {
            return Err(JsonError::LinesWithPath);
        }
        facts.lines = true;
        return Ok(all.into_iter().map(|(v, at)| (v, Some(at))).collect());
    }
    let (mut value, begins) = all.remove(0);
    if let Some(path) = &ask.records {
        let mut read = String::new();
        for key in path.split('.') {
            let J::Obj(fields) = value else {
                return Err(JsonError::NotArray {
                    path: read,
                    holds: value.holds(),
                });
            };
            let keys: Vec<String> = fields.iter().map(|(k, _)| k.clone()).collect();
            let Some(found) = fields.into_iter().find(|(k, _)| k == key).map(|(_, v)| v) else {
                return Err(JsonError::NoKey {
                    path: read,
                    key: key.to_string(),
                    keys,
                });
            };
            if !read.is_empty() {
                read.push('.');
            }
            read.push_str(key);
            value = found;
        }
        facts.path = Some(path.clone());
        return match value {
            J::Arr(items) => Ok(items.into_iter().map(|v| (v, None)).collect()),
            other => Err(JsonError::NotArray {
                path: read,
                holds: other.holds(),
            }),
        };
    }
    match value {
        J::Arr(items) => Ok(items.into_iter().map(|v| (v, None)).collect()),
        // One object in a file named as JSON Lines is the record of its one line (#450).
        J::Obj(_) if ask.lines => {
            facts.lines = true;
            arrays_of_records(&value, "", &mut facts.inside);
            Ok(vec![(value, Some(begins))])
        }
        other => {
            let mut arrays = Vec::new();
            arrays_of_records(&other, "", &mut arrays);
            Err(JsonError::NoRecords {
                holds: other.holds(),
                arrays,
            })
        }
    }
}

/// The fields of a record as leaves: each key whose value is not an object, by its path, and
/// the paths of the objects met.
fn flatten<'a>(
    fields: Vec<(String, J<'a>)>,
    prefix: &str,
    record: usize,
    leaves: &mut Vec<(String, J<'a>)>,
    objects: &mut Vec<String>,
) -> Result<(), JsonError> {
    let mut seen: HashSet<&str> = HashSet::new();
    for (key, _) in &fields {
        if !seen.insert(key.as_str()) {
            return Err(JsonError::RepeatedKey {
                record,
                key: key.clone(),
            });
        }
    }
    for (key, value) in fields {
        let name = if prefix.is_empty() {
            key
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            J::Obj(inner) => {
                objects.push(name.clone());
                flatten(inner, &name, record, leaves, objects)?;
            }
            other => leaves.push((name, other)),
        }
    }
    Ok(())
}

/// The text the file writes for a value, as a variable of values of more than one kind, or
/// a list of items of more than one kind, keeps it: text as it is, and anything else as JSON.
fn text_of(value: &J<'_>) -> String {
    match value {
        J::Str(s) => s.clone(),
        other => {
            let mut out = String::new();
            write_json(other, &mut out);
            out
        }
    }
}

fn write_json(value: &J<'_>, out: &mut String) {
    match value {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Num(text) => out.push_str(text),
        J::Str(s) => {
            out.push('"');
            for c in s.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        J::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(item, out);
            }
            out.push(']');
        }
        J::Obj(fields) => {
            out.push('{');
            for (i, (key, item)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(&J::Str(key.clone()), out);
                out.push(':');
                write_json(item, out);
            }
            out.push('}');
        }
    }
}

/// Whether a number is written as a whole number: no point and no exponent.
fn written_whole(text: &str) -> bool {
    !text.contains(['.', 'e', 'E'])
}

/// The double a number's text names, correctly rounded.
fn double(text: &str) -> f64 {
    text.parse::<f64>().expect("a number the parser accepted")
}

/// A text written as a whole number, digits with or without a sign before them: whether it
/// is below zero, and its digits without the zeros in front. Zero has no digits left and no
/// sign, so that `0`, `-0` and `000` are one number. The digits may be more than an Int or a
/// Float holds. A number of JSON has no plus sign, and a code given as text may.
fn whole_digits(text: &str) -> Option<(bool, &str)> {
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    Some((negative && !digits.is_empty(), digits))
}

/// Whether a value is one `na_values:` names: text equal to a code, or a number equal to a
/// code that is a number. A code and a number both written as whole numbers are equal by
/// their digits, and any other two as Floats, so that `-99` is also `-99.0` (release
/// 0.11.0, step 55a4). As Floats 9007199254740993 and 9007199254740992 are one number, and
/// the code made both missing.
fn is_na_code(value: &J<'_>, na: &[String]) -> bool {
    match value {
        J::Str(s) => na.iter().any(|code| code == s),
        J::Num(text) => na.iter().any(|code| {
            code == text
                || match (whole_digits(code.trim()), whole_digits(text)) {
                    (Some(code), Some(number)) => code == number,
                    _ => code
                        .trim()
                        .parse::<f64>()
                        .is_ok_and(|c| c.is_finite() && c == double(text)),
                }
        }),
        _ => false,
    }
}

/// The kind of the items of a variable of lists, and so the type of its lists.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Items {
    None,
    Int,
    Float,
    Bool,
    Str,
    Mixed,
}

/// A variable of lists: a row that holds no list is `NA`, a single value is a list of one.
fn list_column(cells: &[Option<J<'_>>], at: usize, facts: &mut Facts) -> Column {
    let mut items = Items::None;
    let mut single = 0usize;
    let lists: Vec<Option<Vec<&J<'_>>>> = cells
        .iter()
        .map(|cell| match cell {
            None | Some(J::Null) => None,
            Some(J::Arr(list)) => Some(list.iter().collect()),
            Some(other) => {
                single += 1;
                Some(vec![other])
            }
        })
        .collect();
    for item in lists.iter().flatten().flatten() {
        let kind = match item {
            J::Null => continue,
            J::Num(text) => {
                if written_whole(text) && text.parse::<i64>().is_ok() {
                    Items::Int
                } else {
                    Items::Float
                }
            }
            J::Bool(_) => Items::Bool,
            J::Str(_) => Items::Str,
            J::Arr(_) | J::Obj(_) => Items::Mixed,
        };
        items = match (items, kind) {
            (Items::None, k) => k,
            (a, b) if a == b => a,
            (Items::Int, Items::Float) | (Items::Float, Items::Int) => Items::Float,
            _ => Items::Mixed,
        };
    }
    if single > 0 {
        facts.single_in_lists.push((at, single));
    }
    let (column, kind) = match items {
        Items::Int => (
            Column::int_lists(lists.iter().map(|l| {
                l.as_ref().map(|items| {
                    items
                        .iter()
                        .map(|i| match i {
                            J::Num(t) => t.parse::<i64>().ok(),
                            _ => None,
                        })
                        .collect()
                })
            })),
            "Int",
        ),
        Items::Float => (
            Column::float_lists(lists.iter().map(|l| {
                l.as_ref().map(|items| {
                    items
                        .iter()
                        .map(|i| match i {
                            J::Num(t) => Some(double(t)),
                            _ => None,
                        })
                        .collect()
                })
            })),
            "Float",
        ),
        Items::Bool => (
            Column::bool_lists(lists.iter().map(|l| {
                l.as_ref().map(|items| {
                    items
                        .iter()
                        .map(|i| match i {
                            J::Bool(b) => Some(*b),
                            _ => None,
                        })
                        .collect()
                })
            })),
            "Bool",
        ),
        Items::None | Items::Str | Items::Mixed => {
            if items == Items::Mixed {
                facts.mixed_lists.push(at);
            }
            (
                Column::str_lists(lists.iter().map(|l| {
                    l.as_ref().map(|items| {
                        items
                            .iter()
                            .map(|i| match i {
                                J::Null => None,
                                other => Some(text_of(other)),
                            })
                            .collect()
                    })
                })),
                "Str",
            )
        }
    };
    facts.lists.push((at, kind));
    column
}

/// A variable of single values kept as the file writes them: text as it is, a number with
/// every digit and in the form the file has, true and false as those words.
fn written_column(cells: &[Option<J<'_>>]) -> Column {
    Column::strs(cells.iter().map(|c| match c {
        None | Some(J::Null) => None,
        Some(value) => Some(text_of(value)),
    }))
}

/// A variable of single values, by the kinds they are.
fn value_column(cells: &[Option<J<'_>>], at: usize, facts: &mut Facts) -> Column {
    let (mut bools, mut numbers, mut texts) = (false, false, false);
    let mut all_whole = true;
    for cell in cells.iter().flatten() {
        match cell {
            J::Bool(_) => bools = true,
            J::Num(text) => {
                numbers = true;
                all_whole &= written_whole(text);
            }
            J::Str(_) => texts = true,
            J::Null => {}
            J::Arr(_) | J::Obj(_) => unreachable!("lists and objects are read apart"),
        }
    }
    let kinds = usize::from(bools) + usize::from(numbers) + usize::from(texts);
    if kinds > 1 {
        facts.mixed.push(at);
        return written_column(cells);
    }
    if bools {
        return Column::bools(cells.iter().map(|c| match c {
            Some(J::Bool(b)) => Some(*b),
            _ => None,
        }));
    }
    if numbers {
        if all_whole {
            let ints: Vec<Option<Option<i64>>> = cells
                .iter()
                .map(|c| match c {
                    Some(J::Num(t)) => Some(t.parse::<i64>().ok()),
                    _ => None,
                })
                .collect();
            if ints.iter().all(|i| !matches!(i, Some(None))) {
                return Column::ints(ints.into_iter().map(Option::flatten));
            }
            facts.wide.push(at);
        }
        let mut beyond = 0usize;
        let floats: Vec<Option<f64>> = cells
            .iter()
            .map(|c| match c {
                Some(J::Num(t)) => {
                    let x = double(t);
                    if x.is_infinite() {
                        beyond += 1;
                    }
                    Some(x)
                }
                _ => None,
            })
            .collect();
        if beyond > 0 {
            facts.beyond.push((at, beyond));
        }
        return Column::floats(floats).0;
    }
    if texts {
        return Column::strs(cells.iter().map(|c| match c {
            Some(J::Str(s)) => Some(s.as_str()),
            _ => None,
        }));
    }
    // Nothing but `null`: text, every value `NA`, as an Arrow column of nothing but nulls.
    Column::missing(crate::ColumnType::Str, cells.len())
}

/// A file parsed and not yet typed: the variables in the order they first appear, each with
/// its values as the file writes them, the codes of `na_values:` taken out.
/// [`Parsed::table`] gives each variable its type.
#[derive(Debug, Clone)]
pub struct Parsed<'a> {
    names: Vec<String>,
    cells: Vec<Vec<Option<J<'a>>>>,
    objects_met: HashSet<String>,
    facts: Facts,
}

/// Read a JSON file's text (a byte-order mark taken off already) as a table, each variable
/// of the type its values have in the file.
pub fn read(text: &str, ask: &Ask) -> Result<Read, JsonError> {
    Ok(parse(text, ask)?.table(&[]))
}

/// Why a number's text names no whole number that an Int holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unfit {
    /// It has a digit after the point: `2.5`, `1e-1`.
    Fraction,
    /// It is whole and beyond an Int: a number of twenty digits, `1e30`.
    Beyond,
}

/// The whole number a number's text names, where it names one that an Int holds: `12`,
/// `1.0`, `1e3` and `2.50E1` do, and `2.5`, `1e-1` and a number of twenty digits do not.
/// The digits are read as they stand, with no Float between, so that a whole number beyond
/// 2^53 keeps its last digit. The text is a number of JSON, which the parser has accepted.
fn whole_of(text: &str) -> Result<i64, Unfit> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(at) => {
            let written = &rest[at + 1..];
            // An exponent of more digits than an Int holds is as good as endless.
            let exponent = written
                .parse::<i64>()
                .unwrap_or(if written.starts_with('-') {
                    i64::MIN / 2
                } else {
                    i64::MAX / 2
                });
            (&rest[..at], exponent)
        }
        None => (rest, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    // The number is its digits, the point taken out, times ten to the power `scale`.
    let digits: Vec<u8> = whole.bytes().chain(fraction.bytes()).collect();
    let mut scale = exponent.saturating_sub(fraction.len() as i64);
    let first = digits
        .iter()
        .position(|d| *d != b'0')
        .unwrap_or(digits.len());
    let digits = &digits[first..];
    if digits.is_empty() {
        // Zero, whatever its sign and its exponent.
        return Ok(0);
    }
    let mut end = digits.len();
    while scale < 0 && digits[end - 1] == b'0' {
        end -= 1;
        scale += 1;
    }
    if scale < 0 {
        // A digit is left after the point.
        return Err(Unfit::Fraction);
    }
    let digits = &digits[..end];
    if (digits.len() as i64).saturating_add(scale) > 19 {
        // Twenty digits or more.
        return Err(Unfit::Beyond);
    }
    let mut value = digits
        .iter()
        .fold(0i128, |value, d| value * 10 + i128::from(d - b'0'));
    for _ in 0..scale {
        value *= 10;
    }
    i64::try_from(if negative { -value } else { value }).map_err(|_| Unfit::Beyond)
}

/// A variable declared whole. Where it holds nothing but numbers, each is the whole number
/// its digits name. The first that names none is put among the facts, for the refusal, and
/// the variable is then read as its values give. A variable that holds text, or true and
/// false, is read as its values give as well, and the declaration is applied to what was
/// read.
fn whole_column(cells: &[Option<J<'_>>], at: usize, facts: &mut Facts) -> Column {
    let numbers_only = cells
        .iter()
        .flatten()
        .all(|c| matches!(c, J::Num(_) | J::Null));
    if !numbers_only {
        return value_column(cells, at, facts);
    }
    let mut whole = Vec::with_capacity(cells.len());
    for (row, cell) in cells.iter().enumerate() {
        whole.push(match cell {
            Some(J::Num(text)) => match whole_of(text) {
                Ok(i) => Some(i),
                Err(why) => {
                    facts.not_whole.push(NotWhole {
                        at,
                        row,
                        written: (*text).to_string(),
                        beyond: why == Unfit::Beyond,
                    });
                    return value_column(cells, at, facts);
                }
            },
            _ => None,
        });
    }
    Column::ints(whole)
}

/// Parse a JSON file's text (a byte-order mark taken off already) into its variables.
pub fn parse<'a>(text: &'a str, ask: &Ask) -> Result<Parsed<'a>, JsonError> {
    let mut facts = Facts::default();
    let records = records(text, ask, &mut facts)?;
    let n = records.len();
    facts.records = n;
    let mut names: Vec<String> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut cells: Vec<Vec<Option<J<'_>>>> = Vec::new();
    let mut objects_met: HashSet<String> = HashSet::new();
    for (row, (record, begins)) in records.into_iter().enumerate() {
        let fields = match record {
            J::Obj(fields) => fields,
            other => {
                let line = begins.map_or(0, |at| place(text, at).0);
                return Err(JsonError::NotRecord {
                    record: row + 1,
                    line,
                    holds: other.holds(),
                    lines: facts.lines,
                });
            }
        };
        let mut leaves = Vec::new();
        let mut objects = Vec::new();
        flatten(fields, "", row + 1, &mut leaves, &mut objects)?;
        let mut seen: HashSet<&str> = HashSet::new();
        for (name, _) in &leaves {
            if !seen.insert(name.as_str()) {
                return Err(JsonError::RepeatedName {
                    record: row + 1,
                    name: name.clone(),
                });
            }
        }
        objects_met.extend(objects);
        for (name, value) in leaves {
            let at = match index.get(&name) {
                Some(&at) => at,
                None => {
                    let at = names.len();
                    index.insert(name.clone(), at);
                    names.push(name);
                    cells.push(vec![None; n]);
                    at
                }
            };
            cells[at][row] = Some(value);
        }
    }
    // `na_values:` before the types: a code among numbers leaves the variable numeric.
    if !ask.na.is_empty() {
        for (at, column) in cells.iter_mut().enumerate() {
            let mut hits = 0usize;
            for cell in column.iter_mut() {
                if cell.as_ref().is_some_and(|v| is_na_code(v, &ask.na)) {
                    *cell = Some(J::Null);
                    hits += 1;
                }
            }
            if hits > 0 {
                facts.na_cells.push((at, hits));
            }
        }
    }
    Ok(Parsed {
        names,
        cells,
        objects_met,
        facts,
    })
}

impl Parsed<'_> {
    /// The names of the variables, as the file gives them, in the order they first appear.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The table. A variable is of the type its values have in the file, but one that
    /// `declared` names by its position: declared text, it is Str whatever its values are,
    /// each as the file writes it, and declared whole, its numbers are read from their
    /// digits (release 0.11.0, step 55a3). A variable of lists is read as it is in either
    /// case.
    pub fn table(self, declared: &[(usize, Declared)]) -> Read {
        let Parsed {
            names,
            cells,
            objects_met,
            mut facts,
        } = self;
        let mut columns = Vec::with_capacity(names.len());
        for (at, column) in cells.iter().enumerate() {
            let lists = column.iter().flatten().any(|c| matches!(c, J::Arr(_)));
            let how = declared.iter().find(|(d, _)| *d == at).map(|(_, how)| *how);
            columns.push(match how {
                _ if lists => list_column(column, at, &mut facts),
                Some(Declared::Text) => written_column(column),
                Some(Declared::Whole) => whole_column(column, at, &mut facts),
                None => value_column(column, at, &mut facts),
            });
            if names[at].contains('.') {
                let parent = &names[at][..names[at].rfind('.').expect("a dot")];
                if objects_met.contains(parent) {
                    facts.nested.push(at);
                }
            }
            if objects_met.contains(&names[at]) {
                facts.both.push(at);
            }
        }
        let table = Table::new(names.into_iter().zip(columns).collect())
            .expect("the names of one file's variables are distinct");
        Read { table, facts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;

    fn read_text(text: &str) -> Read {
        read(text, &Ask::default()).unwrap()
    }

    fn error(text: &str) -> JsonError {
        read(text, &Ask::default()).unwrap_err()
    }

    fn cell(read: &Read, name: &str, row: usize) -> String {
        let column = read.table.column(name).expect("a column");
        match column.get(row) {
            None | Some(Value::Na) => "NA".to_string(),
            Some(Value::Int(i)) => format!("{i}"),
            Some(Value::Float(x)) => format!("{x:?}"),
            Some(Value::Bool(b)) => format!("{b}"),
            Some(Value::Str(s)) => format!("{s:?}"),
            Some(Value::Opaque(o)) => o,
            Some(other) => format!("{other:?}"),
        }
    }

    #[test]
    fn records_become_rows_and_objects_dotted_columns() {
        let r = read_text(
            r#"[{"id":1,"address":{"city":"Leeds"}},{"id":2,"address":{"city":"York","zip":"Y1"},"name":"b"}]"#,
        );
        assert_eq!(
            r.table.names(),
            ["id", "address.city", "address.zip", "name"]
        );
        assert_eq!(cell(&r, "address.zip", 0), "NA");
        assert_eq!(cell(&r, "address.zip", 1), "\"Y1\"");
        assert_eq!(r.facts.nested, [1, 2]);
        assert_eq!(r.facts.records, 2);
    }

    #[test]
    fn each_variable_has_the_type_its_values_have() {
        let r = read_text(
            r#"[{"i":1,"f":1,"b":true,"s":"a","m":1,"n":null,"w":9223372036854775807},
                {"i":-2,"f":2.5,"b":false,"s":"NA","m":"a","n":null,"w":9223372036854775808},
                {"i":null,"f":1e400,"m":true}]"#,
        );
        let ty = |n: &str| r.table.column(n).unwrap().ty().name();
        assert_eq!(
            [
                ty("i"),
                ty("f"),
                ty("b"),
                ty("s"),
                ty("m"),
                ty("n"),
                ty("w")
            ],
            ["Int", "Float", "Bool", "Str", "Str", "Str", "Float"]
        );
        assert_eq!(cell(&r, "m", 2), "\"true\"");
        assert_eq!(cell(&r, "s", 1), "\"NA\"");
        assert_eq!(cell(&r, "f", 2), "inf");
        assert_eq!(r.facts.mixed, [4]);
        assert_eq!(r.facts.wide, [6]);
        assert_eq!(r.facts.beyond, [(1, 1)]);
    }

    #[test]
    fn arrays_are_lists_of_the_type_their_items_have() {
        let r = read_text(
            r#"[{"x":[1,2],"y":[1,"a"],"z":5},{"x":[],"y":[{"k":1}],"z":[1.5]},{"x":null}]"#,
        );
        assert_eq!(cell(&r, "x", 0), "<list 2>");
        assert_eq!(cell(&r, "x", 1), "<list 0>");
        assert_eq!(cell(&r, "x", 2), "NA");
        assert_eq!(r.facts.lists, [(0, "Int"), (1, "Str"), (2, "Float")]);
        assert_eq!(r.facts.mixed_lists, [1]);
        assert_eq!(r.facts.single_in_lists, [(2, 1)]);
    }

    #[test]
    fn json_lines_and_a_path_to_the_records() {
        let r = read_text("{\"a\":1}\n{\"a\":2,\"b\":\"x\"}\n");
        assert!(r.facts.lines);
        assert_eq!(r.table.rows(), 2);
        let ask = Ask {
            records: Some("data.items".into()),
            ..Ask::default()
        };
        let r = read(r#"{"meta":1,"data":{"items":[{"k":1},{"k":2}]}}"#, &ask).unwrap();
        assert_eq!(r.table.rows(), 2);
        assert_eq!(r.facts.path.as_deref(), Some("data.items"));
        assert_eq!(
            error(r#"{"meta":1,"data":{"items":[{"k":1}],"more":{"rows":[{"a":1}]}}}"#),
            JsonError::NoRecords {
                holds: "an object",
                arrays: vec!["data.items".into(), "data.more.rows".into()]
            }
        );
        assert!(matches!(
            read(
                r#"{"data":{"items":[]}}"#,
                &Ask {
                    records: Some("data.rows".into()),
                    ..Ask::default()
                }
            ),
            Err(JsonError::NoKey { .. })
        ));
        assert_eq!(
            read("{\"a\":1}\n{\"a\":2}", &ask).unwrap_err(),
            JsonError::LinesWithPath
        );
    }

    #[test]
    fn one_object_is_one_record_only_in_a_file_named_json_lines() {
        let named = Ask {
            lines: true,
            ..Ask::default()
        };
        // With its line end and without, after an empty line, and with the line end of Windows.
        for text in [
            "{\"a\":1,\"b\":{\"c\":\"x\"}}\n",
            "{\"a\":1,\"b\":{\"c\":\"x\"}}",
            "\n  {\"a\":1,\"b\":{\"c\":\"x\"}}\r\n\r\n",
        ] {
            let r = read(text, &named).unwrap();
            assert!(r.facts.lines, "{text:?}");
            assert_eq!((r.facts.records, r.table.rows()), (1, 1), "{text:?}");
            assert_eq!(r.table.names(), ["a", "b.c"]);
            assert_eq!(cell(&r, "a", 0), "1");
            assert_eq!(cell(&r, "b.c", 0), "\"x\"");
            assert_eq!(r.facts.nested, [1]);
            assert!(r.facts.inside.is_empty());
            // Under another name the same text is an object that holds no records.
            assert_eq!(
                error(text),
                JsonError::NoRecords {
                    holds: "an object",
                    arrays: vec![]
                },
                "{text:?}"
            );
        }
        // The one record is read as a record of many is: its types, and what `na_values:` takes.
        let coded = Ask {
            lines: true,
            na: vec!["-99".into()],
            ..Ask::default()
        };
        let r = read(
            "{\"i\":7,\"f\":1.5,\"b\":true,\"s\":\"a\",\"x\":-99,\"l\":[1,2]}\n",
            &coded,
        )
        .unwrap();
        let ty = |n: &str| r.table.column(n).unwrap().ty().name();
        assert_eq!(
            [ty("i"), ty("f"), ty("b"), ty("s")],
            ["Int", "Float", "Bool", "Str"]
        );
        assert_eq!(cell(&r, "x", 0), "NA");
        assert_eq!(r.facts.na_cells, [(4, 1)]);
        assert_eq!(r.facts.lists.len(), 1);
        // An array is the records of a JSON file under either name, and no other value is a
        // record under either.
        let r = read("[{\"a\":1},{\"a\":2}]\n", &named).unwrap();
        assert!(!r.facts.lines);
        assert_eq!(r.table.rows(), 2);
        for (text, holds) in [
            ("7\n", "a number"),
            ("\"a\"\n", "text"),
            ("null\n", "null"),
            ("true\n", "true or false"),
        ] {
            let refused = JsonError::NoRecords {
                holds,
                arrays: vec![],
            };
            assert_eq!(read(text, &named).unwrap_err(), refused, "{text}");
            assert_eq!(error(text), refused, "{text}");
        }
        // An array of records inside the one record is said, as the refusal says it under
        // another name, and an array of other values is not.
        let wraps = "{\"n\":2,\"data\":{\"items\":[{\"k\":1},{\"k\":2}]},\"last\":[{\"z\":0}],\"tags\":[1,2]}\n";
        let r = read(wraps, &named).unwrap();
        assert_eq!((r.facts.records, r.table.rows()), (1, 1));
        assert_eq!(r.facts.inside, ["data.items", "last"]);
        assert_eq!(
            error(wraps),
            JsonError::NoRecords {
                holds: "an object",
                arrays: vec!["data.items".into(), "last".into()]
            }
        );
        // `records:` leads into the one object, as it does in a JSON file.
        let inside = Ask {
            records: Some("data".into()),
            lines: true,
            ..Ask::default()
        };
        let r = read("{\"data\":[{\"k\":1},{\"k\":2}]}\n", &inside).unwrap();
        assert!(!r.facts.lines);
        assert!(r.facts.inside.is_empty());
        assert_eq!((r.table.rows(), r.facts.path.as_deref()), (2, Some("data")));
        assert!(matches!(
            read("{\"k\":1}\n", &inside),
            Err(JsonError::NoKey { .. })
        ));
        // More than one value is JSON Lines under either name, and `records:` is not for it.
        for ask in [Ask::default(), named.clone()] {
            let r = read("{\"a\":[{\"k\":1}]}\n{\"a\":[{\"k\":2}]}\n", &ask).unwrap();
            assert!(r.facts.lines);
            assert!(r.facts.inside.is_empty());
            assert_eq!(r.table.rows(), 2);
        }
        assert_eq!(
            read("{\"data\":[]}\n{\"data\":[]}\n", &inside).unwrap_err(),
            JsonError::LinesWithPath
        );
        // A key given twice in the one record is refused as in any record.
        assert!(matches!(
            read("{\"a\":1,\"a\":2}\n", &named),
            Err(JsonError::RepeatedKey { record: 1, .. })
        ));
    }

    #[test]
    fn what_is_not_json_is_refused_where_it_stands() {
        for (text, line, column) in [
            ("[{\"x\":NaN}]", 1, 7),
            ("[{\"x\":1},]", 1, 10),
            ("[{\"x\":01}]", 1, 7),
            ("[{\"x\":\"\\ud83d\"}]", 1, 8),
            ("[{\"x\":1}] trailing", 1, 11),
            ("[\n{\"x\":\"a\tb\"}]", 2, 8),
            ("[{\"x\":1}", 1, 9),
        ] {
            match error(text) {
                JsonError::Damaged {
                    line: l, column: c, ..
                } => {
                    assert_eq!((l, c), (line, column), "{text}")
                }
                other => panic!("{text}: {other:?}"),
            }
        }
        assert!(matches!(error(&"[".repeat(300)), JsonError::TooDeep { .. }));
        assert_eq!(error("  \n "), JsonError::Nothing);
        assert!(matches!(
            error(r#"[{"a":1,"a":2}]"#),
            JsonError::RepeatedKey { record: 1, .. }
        ));
        assert!(matches!(
            error(r#"[{"a.b":1,"a":{"b":2}}]"#),
            JsonError::RepeatedName { record: 1, .. }
        ));
        assert!(matches!(
            error("[{\"a\":1},2]"),
            JsonError::NotRecord {
                record: 2,
                holds: "a number",
                ..
            }
        ));
    }

    #[test]
    fn na_values_apply_to_text_and_numbers() {
        let ask = Ask {
            na: vec!["-99".into(), "missing".into()],
            ..Ask::default()
        };
        let r = read(
            r#"[{"x":-99,"s":"missing"},{"x":-99.0,"s":"a"},{"x":3,"s":"b"}]"#,
            &ask,
        )
        .unwrap();
        assert_eq!(r.table.column("x").unwrap().ty().name(), "Int");
        assert_eq!(r.facts.na_cells, [(0, 2), (1, 1)]);
    }

    /// The text of a cell, as it is.
    fn text(read: &Read, name: &str, row: usize) -> String {
        match read.table.column(name).expect("a column").get(row) {
            Some(Value::Str(s)) => s.to_string(),
            other => panic!("not text: {other:?}"),
        }
    }

    fn what(text: &str) -> String {
        match error(text) {
            JsonError::Damaged { what, .. } => what,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn every_escape_of_text_is_read_as_its_character() {
        // Each of the eight escapes of one letter, with text before, between and after.
        let r = read_text(r#"[{"x":"a\"b\\c\/d\be\ff\ng\rh\ti"}]"#);
        assert_eq!(text(&r, "x", 0), "a\"b\\c/d\u{8}e\u{c}f\ng\rh\ti");
        // `\u` and four digits, in either case of the letters, with text after it, and the
        // characters on each side of the two ranges that halves are written in.
        let r =
            read_text(r#"[{"a":"\u0041\u00e9z","b":"\u00E9\u4e2d!","c":"\ud7ff|\ue000|\uffff"}]"#);
        assert_eq!(text(&r, "a", 0), "A\u{e9}z");
        assert_eq!(text(&r, "b", 0), "\u{e9}\u{4e2d}!");
        assert_eq!(text(&r, "c", 0), "\u{d7ff}|\u{e000}|\u{ffff}");
        // A character beyond the first 65,536, written as its two halves: the first and the
        // last there are, and ones whose halves are both away from the start of their range.
        let r = read_text(
            r#"[{"a":"\ud83d\ude00!","b":"\ud800\udc00","c":"\udbff\udfff","d":"x\ud834\udd1ey\ud83d\ude00"}]"#,
        );
        assert_eq!(text(&r, "a", 0), "\u{1f600}!");
        assert_eq!(text(&r, "b", 0), "\u{10000}");
        assert_eq!(text(&r, "c", 0), "\u{10ffff}");
        assert_eq!(text(&r, "d", 0), "x\u{1d11e}y\u{1f600}");
    }

    #[test]
    fn what_is_wrong_in_text_is_named_as_it_stands() {
        assert_eq!(what(r#"[{"x":"a\qz"}]"#), "`\\q` is not an escape of JSON");
        assert_eq!(
            what(r#"[{"x":"\ud83dz"}]"#),
            "an escape `\\u` holds the first half of a character, and the second half does not follow"
        );
        assert_eq!(
            what(r#"[{"x":"\ud83d\u0041"}]"#),
            "an escape `\\u` holds the first half of a character, and the second half does not follow"
        );
        assert_eq!(
            what(r#"[{"x":"\ude00"}]"#),
            "an escape `\\u` holds the second half of a character without the first"
        );
        assert_eq!(
            what(r#"[{"x":"\u00g9"}]"#),
            "an escape `\\u` is followed by four hexadecimal digits"
        );
        // A word that is no value is named whole, with an underscore inside it.
        assert_eq!(
            what(r#"[{"x":nul_l}]"#),
            "`nul_l` is not a value of JSON, which has numbers, text, true, false and null"
        );
        // A control character is named by its number, and any other character is shown.
        assert_eq!(
            what("[{\"x\":\u{1}}]"),
            "a value is wanted, and the character U+0001 stands there"
        );
        assert_eq!(
            what("[{\"x\":?}]"),
            "a value is wanted, and `?` stands there"
        );
    }

    #[test]
    fn the_depth_counted_is_that_of_the_place_and_not_of_what_was_read_before() {
        // Three hundred arrays, or objects, side by side are no deeper than one of them: more
        // than the deepest nesting allowed, were each one counted and never left.
        for one in ["[]", "[1]", "{}", "{\"a\":1}", "[[]]", "{\"a\":{}}"] {
            let side_by_side = format!("[{}]", vec![one; 300].join(","));
            let read = values(&side_by_side).unwrap_or_else(|e| panic!("{one}: {e:?}"));
            match &read[0].0 {
                J::Arr(items) => assert_eq!(items.len(), 300, "{one}"),
                other => panic!("{one}: {other:?}"),
            }
        }
        // At the limit, with neighbours before it at every level.
        let deepest = format!(
            "{}{}",
            "[[],".repeat(DEEPEST - 1) + "[]",
            "]".repeat(DEEPEST - 1)
        );
        assert!(values(&deepest).is_ok());
        let deeper = format!("{}{}", "[[],".repeat(DEEPEST) + "[]", "]".repeat(DEEPEST));
        assert!(matches!(values(&deeper), Err(JsonError::TooDeep { .. })));
    }

    #[test]
    fn a_value_kept_as_text_is_written_as_json_writes_it() {
        // A list whose items are of more than one kind keeps each as text: text as it is,
        // and anything else as JSON writes it, with no space and every mark escaped.
        let written = |value: &str| {
            let parsed = values(value).unwrap();
            text_of(&parsed[0].0)
        };
        assert_eq!(written(r#""a b""#), "a b");
        assert_eq!(written("[2, 3 ,4]"), "[2,3,4]");
        assert_eq!(written("[ ]"), "[]");
        assert_eq!(written("[7]"), "[7]");
        assert_eq!(
            written(r#"{"k": true, "m": [], "n": null}"#),
            r#"{"k":true,"m":[],"n":null}"#
        );
        assert_eq!(written("{ }"), "{}");
        assert_eq!(written(r#"{"k":1.50}"#), r#"{"k":1.50}"#);
        // Inside JSON, text is in quotes, with a quote, a backslash and the characters below
        // a space escaped, and a space and every other character as it is.
        assert_eq!(
            written(r#"["a b~\u00e9", "q\"b\\s", "n\nr\rt\t", "\u0001\u001f\u0020\u007f"]"#),
            "[\"a b~\u{e9}\",\"q\\\"b\\\\s\",\"n\\nr\\rt\\t\",\"\\u0001\\u001f \u{7f}\"]"
        );
        // A list of a frame whose items are of more than one kind is a list of such text.
        let r = read_text(r#"[{"x":[1,"a b",[2,3],{"k":"v\u0001","m":[]},true]}]"#);
        assert_eq!(cell(&r, "x", 0), "<list 5>");
        assert_eq!(r.facts.lists, [(0, "Str")]);
        assert_eq!(r.facts.mixed_lists, [0]);
        // A list of whole numbers is a list of Int where an Int holds each of them, and of
        // Float where one is written whole and is beyond an Int.
        let r = read_text(
            r#"[{"a":[1,9223372036854775807],"b":[1,12345678901234567890],"c":[1,1e2]}]"#,
        );
        assert_eq!(r.facts.lists, [(0, "Int"), (1, "Float"), (2, "Float")]);
    }

    #[test]
    fn an_object_with_no_records_names_at_most_five_arrays_inside_it() {
        let fields: Vec<String> = "abcdefg"
            .chars()
            .map(|key| format!("\"{key}\":[{{\"x\":1}}]"))
            .collect();
        match error(&format!("{{{}}}", fields.join(","))) {
            JsonError::NoRecords { holds, arrays } => {
                assert_eq!(holds, "an object");
                assert_eq!(arrays, ["a", "b", "c", "d", "e"]);
            }
            other => panic!("{other:?}"),
        }
        // The same inside an object inside it, where the count goes on from the outer one.
        let text = format!("{{\"p\":[{{\"x\":1}}],\"in\":{{{}}}}}", fields.join(","));
        match error(&text) {
            JsonError::NoRecords { arrays, .. } => {
                assert_eq!(arrays, ["p", "in.a", "in.b", "in.c", "in.d"]);
            }
            other => panic!("{other:?}"),
        }
    }
}
