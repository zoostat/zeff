//! The JSON of a result's description (Engine and Project Specification, section 8.3, point 5):
//! written the same way on every machine, and read back exactly. A number is kept as the text
//! it is written in, so that a whole number of 64 bits and a decimal both come back as the
//! value that was written, which a reader that passes every number through a float cannot do.

use std::fmt::Write as _;

/// A JSON value. The members of an object keep their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    /// A number, as written: `-12`, `0.1`, `1e300`.
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn int(n: i64) -> Json {
        Json::Number(n.to_string())
    }

    pub fn count(n: usize) -> Json {
        Json::Number(n.to_string())
    }

    /// A decimal: the shortest text that reads back as the same number, bit for bit. A number
    /// that is not finite has no JSON form and is written as the text `NaN`, `inf` or `-inf`.
    pub fn float(x: f64) -> Json {
        if x.is_nan() {
            Json::String("NaN".to_string())
        } else if x.is_infinite() {
            Json::String(if x > 0.0 { "inf" } else { "-inf" }.to_string())
        } else {
            // The standard library's shortest form: digits, a point or an exponent, as JSON
            // writes a number.
            Json::Number(format!("{x:?}"))
        }
    }

    pub fn text(s: impl Into<String>) -> Json {
        Json::String(s.into())
    }

    pub fn texts<S: AsRef<str>>(items: &[S]) -> Json {
        Json::Array(items.iter().map(|s| Json::text(s.as_ref())).collect())
    }

    pub fn optional_text(s: Option<&str>) -> Json {
        s.map_or(Json::Null, Json::text)
    }

    pub fn object(members: Vec<(&str, Json)>) -> Json {
        Json::Object(
            members
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect(),
        )
    }

    /// The member `name` of an object.
    pub fn get(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    /// A whole number written without a point or an exponent.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Json::Number(text) => text.parse().ok(),
            _ => None,
        }
    }

    pub fn as_count(&self) -> Option<usize> {
        match self {
            Json::Number(text) => text.parse().ok(),
            _ => None,
        }
    }

    /// A decimal as [`Json::float`] wrote it: a number, or one of the three texts.
    pub fn as_float(&self) -> Option<f64> {
        match self {
            Json::Number(text) => text.parse::<f64>().ok().filter(|x| x.is_finite()),
            Json::String(text) => match text.as_str() {
                "NaN" => Some(f64::NAN),
                "inf" => Some(f64::INFINITY),
                "-inf" => Some(f64::NEG_INFINITY),
                _ => None,
            },
            _ => None,
        }
    }

    /// The value as text: two spaces a level, one member or item a line, a line break at the
    /// end. The same value gives the same bytes.
    pub fn write(&self) -> String {
        let mut out = String::new();
        self.write_into(&mut out, 0);
        out.push('\n');
        out
    }

    /// The value as one line of text, with no line break: what a host hands to an interface
    /// as a message.
    pub fn line(&self) -> String {
        let mut out = String::new();
        self.line_into(&mut out);
        out
    }

    fn line_into(&self, out: &mut String) {
        match self {
            Json::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    item.line_into(out);
                }
                out.push(']');
            }
            Json::Object(members) => {
                out.push('{');
                for (i, (name, value)) in members.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write_string(out, name);
                    out.push_str(": ");
                    value.line_into(out);
                }
                out.push('}');
            }
            plain => plain.write_into(out, 0),
        }
    }

    fn write_into(&self, out: &mut String, depth: usize) {
        let indent = |out: &mut String, depth: usize| {
            for _ in 0..depth {
                out.push_str("  ");
            }
        };
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Number(text) => out.push_str(text),
            Json::String(s) => write_string(out, s),
            Json::Array(items) if items.is_empty() => out.push_str("[]"),
            Json::Array(items) => {
                // A list of plain values stays on one line, as a row of cells reads.
                if items
                    .iter()
                    .all(|i| !matches!(i, Json::Array(_) | Json::Object(_)))
                {
                    out.push('[');
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        item.write_into(out, depth);
                    }
                    out.push(']');
                    return;
                }
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    indent(out, depth + 1);
                    item.write_into(out, depth + 1);
                    out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
                }
                indent(out, depth);
                out.push(']');
            }
            Json::Object(members) if members.is_empty() => out.push_str("{}"),
            Json::Object(members) => {
                out.push_str("{\n");
                for (i, (name, value)) in members.iter().enumerate() {
                    indent(out, depth + 1);
                    write_string(out, name);
                    out.push_str(": ");
                    value.write_into(out, depth + 1);
                    out.push_str(if i + 1 < members.len() { ",\n" } else { "\n" });
                }
                indent(out, depth);
                out.push('}');
            }
        }
    }

    /// The value `text` is, or `None` when it is not one JSON value with nothing after it.
    /// Stricter than JSON in one way, which costs a reader of the engine's own files nothing:
    /// an object that names a member twice is refused.
    pub fn parse(text: &str) -> Option<Json> {
        let mut parser = Parser {
            bytes: text.as_bytes(),
            at: 0,
            depth: 0,
        };
        let value = parser.value()?;
        parser.space();
        (parser.at == parser.bytes.len()).then_some(value)
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// How deep a description may nest: far beyond any result, and short of the stack.
const DEEPEST: usize = 256;

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while matches!(self.bytes.get(self.at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    fn word(&mut self, word: &str, value: Json) -> Option<Json> {
        self.bytes[self.at..].starts_with(word.as_bytes()).then(|| {
            self.at += word.len();
            value
        })
    }

    fn value(&mut self) -> Option<Json> {
        self.space();
        match *self.bytes.get(self.at)? {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => self.string().map(Json::String),
            b'[' => {
                self.depth += 1;
                if self.depth > DEEPEST {
                    return None;
                }
                self.at += 1;
                let mut items = Vec::new();
                self.space();
                if self.bytes.get(self.at) == Some(&b']') {
                    self.at += 1;
                } else {
                    loop {
                        items.push(self.value()?);
                        self.space();
                        match self.bytes.get(self.at)? {
                            b',' => self.at += 1,
                            b']' => {
                                self.at += 1;
                                break;
                            }
                            _ => return None,
                        }
                    }
                }
                self.depth -= 1;
                Some(Json::Array(items))
            }
            b'{' => {
                self.depth += 1;
                if self.depth > DEEPEST {
                    return None;
                }
                self.at += 1;
                let mut members: Vec<(String, Json)> = Vec::new();
                self.space();
                if self.bytes.get(self.at) == Some(&b'}') {
                    self.at += 1;
                } else {
                    loop {
                        self.space();
                        let name = self.string()?;
                        if members.iter().any(|(n, _)| *n == name) {
                            return None;
                        }
                        self.space();
                        if self.bytes.get(self.at) != Some(&b':') {
                            return None;
                        }
                        self.at += 1;
                        let value = self.value()?;
                        members.push((name, value));
                        self.space();
                        match self.bytes.get(self.at)? {
                            b',' => self.at += 1,
                            b'}' => {
                                self.at += 1;
                                break;
                            }
                            _ => return None,
                        }
                    }
                }
                self.depth -= 1;
                Some(Json::Object(members))
            }
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    /// A number as JSON writes one: a minus sign, digits with no needless leading zero, a
    /// fraction, an exponent.
    fn number(&mut self) -> Option<Json> {
        let start = self.at;
        if self.bytes.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        let digits = |p: &mut Self| -> usize {
            let from = p.at;
            while matches!(p.bytes.get(p.at), Some(b'0'..=b'9')) {
                p.at += 1;
            }
            p.at - from
        };
        let whole_from = self.at;
        let whole = digits(self);
        if whole == 0 || (whole > 1 && self.bytes[whole_from] == b'0') {
            return None;
        }
        if self.bytes.get(self.at) == Some(&b'.') {
            self.at += 1;
            if digits(self) == 0 {
                return None;
            }
        }
        if matches!(self.bytes.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.bytes.get(self.at), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if digits(self) == 0 {
                return None;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.at]).ok()?;
        Some(Json::Number(text.to_string()))
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.bytes.get(self.at..self.at + 4)?;
        let text = std::str::from_utf8(digits).ok()?;
        if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(text, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if self.bytes.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            match *self.bytes.get(self.at)? {
                b'"' => {
                    self.at += 1;
                    // The text between the quotes was UTF-8, and each escape adds a whole
                    // character.
                    return String::from_utf8(out).ok();
                }
                b'\\' => {
                    self.at += 1;
                    let escape = *self.bytes.get(self.at)?;
                    self.at += 1;
                    let c = match escape {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let first = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&first) {
                                // The first half of a pair: the second must follow.
                                if self.bytes.get(self.at..self.at + 2) != Some(b"\\u") {
                                    return None;
                                }
                                self.at += 2;
                                let second = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&second) {
                                    return None;
                                }
                                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                            } else {
                                first
                            };
                            char::from_u32(code)?
                        }
                        _ => return None,
                    };
                    let mut buffer = [0u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                }
                b if b < 0x20 => return None,
                b => {
                    out.push(b);
                    self.at += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_written_is_read_back_as_itself() {
        let value = Json::object(vec![
            ("nothing", Json::Null),
            ("yes", Json::Bool(true)),
            ("large", Json::int(i64::MIN)),
            ("larger", Json::int(i64::MAX)),
            ("tenth", Json::float(0.1)),
            ("tiny", Json::float(5e-324)),
            ("huge", Json::float(f64::MAX)),
            ("minus nought", Json::float(-0.0)),
            ("not a number", Json::float(f64::NAN)),
            ("endless", Json::float(f64::NEG_INFINITY)),
            (
                "text",
                Json::text("a \"quoted\" \\ line\nbreak\ttab \u{1} é 😀"),
            ),
            (
                "rows",
                Json::Array(vec![Json::texts(&["a", "b"]), Json::Array(Vec::new())]),
            ),
            ("empty", Json::Object(Vec::new())),
        ]);
        let text = value.write();
        assert_eq!(Json::parse(&text), Some(value.clone()));
        assert_eq!(Json::parse(&text).unwrap().write(), text);
        // Whole numbers of 64 bits, and decimals to the bit.
        assert_eq!(value.get("large").unwrap().as_int(), Some(i64::MIN));
        assert_eq!(value.get("larger").unwrap().as_int(), Some(i64::MAX));
        for (name, x) in [
            ("tenth", 0.1f64),
            ("tiny", 5e-324),
            ("huge", f64::MAX),
            ("minus nought", -0.0),
        ] {
            let read = value.get(name).unwrap().as_float().unwrap();
            assert_eq!(read.to_bits(), x.to_bits(), "{name}");
        }
        assert!(
            value
                .get("not a number")
                .unwrap()
                .as_float()
                .unwrap()
                .is_nan()
        );
        assert_eq!(
            value.get("endless").unwrap().as_float(),
            Some(f64::NEG_INFINITY)
        );
    }

    #[test]
    fn what_another_writer_may_write_is_read() {
        let read = Json::parse(" {\"a\" : [1 , 2.50, -3e+2], \"b\":\"\\u00e9\\ud83d\\ude00\\/\"} ")
            .unwrap();
        assert_eq!(
            read.get("a").unwrap().as_array().unwrap()[2].as_float(),
            Some(-300.0)
        );
        assert_eq!(read.get("b").unwrap().as_str(), Some("é😀/"));
        assert_eq!(read.get("a").unwrap().as_array().unwrap()[1].as_int(), None);
    }

    #[test]
    fn what_is_not_one_json_value_is_refused() {
        for text in [
            "",
            "{",
            "[1,]",
            "{\"a\":1,}",
            "{\"a\":1 \"b\":2}",
            "{\"a\":1,\"a\":2}",
            "01",
            "1.",
            "-",
            "1e",
            "+1",
            ".5",
            "NaN",
            "\"open",
            "\"bad \\x escape\"",
            "\"half \\ud83d pair\"",
            "\"a\nb\"",
            "nul",
            "1 2",
            "[1] x",
        ] {
            assert_eq!(Json::parse(text), None, "{text:?}");
        }
        // Nesting past the limit is refused and does not exhaust the stack.
        let deep = "[".repeat(100_000);
        assert_eq!(Json::parse(&deep), None);
        let nested = format!("{}1{}", "[".repeat(200), "]".repeat(200));
        assert!(Json::parse(&nested).is_some());
    }

    #[test]
    fn a_value_on_one_line_reads_back_as_itself() {
        let value = Json::object(vec![
            (
                "a",
                Json::Array(vec![Json::int(1), Json::Null, Json::Bool(true)]),
            ),
            ("b", Json::text("two\nlines, a \"quote\" and é")),
            (
                "c",
                Json::Array(vec![Json::object(vec![("d", Json::Object(Vec::new()))])]),
            ),
            ("e", Json::Array(Vec::new())),
            ("f", Json::float(0.1)),
        ]);
        let line = value.line();
        assert_eq!(
            line,
            "{\"a\": [1, null, true], \"b\": \"two\\nlines, a \\\"quote\\\" and é\", \"c\": [{\"d\": {}}], \"e\": [], \"f\": 0.1}"
        );
        assert!(!line.contains('\n'));
        assert_eq!(Json::parse(&line), Some(value.clone()));
        assert_eq!(Json::parse(&value.write()), Some(value));
        assert_eq!(Json::Null.line(), "null");
        assert_eq!(Json::text("x").line(), "\"x\"");
    }
}
