//! The text functions of release 0.7.0, step 5 (catalogue rows 83 to 85, 87, 88 and 92 to 94;
//! Language Reference, section 3.8, "Text"): `upper` and `lower` by Unicode simple case mapping,
//! one scalar value to one; `trim` of Unicode white space; `starts_with` and `ends_with`;
//! `slice` and `pad` counting Unicode scalar values from 1; and `join` of a list of texts. Each
//! works on one text and applies row by row to a column through the lifting rule (section 3.7,
//! "Columns and scalars"); `NA` gives `NA`.

use zeff_core::runtime::{Args, CallContext, Fail, Function, fail};
use zeff_core::value::Value;
use zeff_diagnostics::Diagnostic;
use zeff_registry::{DiagnosticDecl, FunctionSpec, ParamSpec};

/// Z9001: a body reached with an argument the checker would have refused.
fn internal(ctx: &CallContext<'_>, what: &str) -> Fail {
    fail(
        Diagnostic::error(
            "Z9001",
            format!("internal error: this is a bug in Zeff, not in your script ({what})"),
        )
        .in_file(ctx.script)
        .primary(ctx.callee_span, "the call that failed"),
    )
}

/// The text at argument `i`, `None` for `NA` or an argument left out.
fn text_at<'a>(ctx: &CallContext<'_>, args: &'a Args, i: usize) -> Result<Option<&'a str>, Fail> {
    match args.get(i) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Str(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(internal(ctx, "an argument that is not text")),
    }
}

/// The whole number at argument `i`, `None` for `NA` or an argument left out.
fn int_at(ctx: &CallContext<'_>, args: &Args, i: usize) -> Result<Option<i64>, Fail> {
    match args.get(i) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Int(n)) => Ok(Some(*n)),
        Some(_) => Err(internal(ctx, "an argument that is not an Int")),
    }
}

/// The characters whose full upper-case mapping is longer than one character and whose simple
/// mapping is another character: the Greek small letters with a subscript iota (`ᾀ` to `ᾧ`,
/// `ᾳ`, `ῃ`, `ῳ`), whose simple mapping is the capital with the iota beneath, `ᾈ` to `ᾯ`, `ᾼ`,
/// `ῌ`, `ῼ`. The other characters with a longer full mapping, `ß`, `ﬁ` or `ŉ`, have no simple
/// mapping and stay as they are. From the Unicode Character Database, version 17.0.0, the
/// version the standard library's own tables have (`UnicodeData.txt`, field 12), under the
/// Unicode License v3 (open decision #418, A2; release 0.11.0, step 64d). Sorted by the first
/// character.
const LONGER_UPPER: [(char, char); 27] = [
    ('\u{1f80}', '\u{1f88}'),
    ('\u{1f81}', '\u{1f89}'),
    ('\u{1f82}', '\u{1f8a}'),
    ('\u{1f83}', '\u{1f8b}'),
    ('\u{1f84}', '\u{1f8c}'),
    ('\u{1f85}', '\u{1f8d}'),
    ('\u{1f86}', '\u{1f8e}'),
    ('\u{1f87}', '\u{1f8f}'),
    ('\u{1f90}', '\u{1f98}'),
    ('\u{1f91}', '\u{1f99}'),
    ('\u{1f92}', '\u{1f9a}'),
    ('\u{1f93}', '\u{1f9b}'),
    ('\u{1f94}', '\u{1f9c}'),
    ('\u{1f95}', '\u{1f9d}'),
    ('\u{1f96}', '\u{1f9e}'),
    ('\u{1f97}', '\u{1f9f}'),
    ('\u{1fa0}', '\u{1fa8}'),
    ('\u{1fa1}', '\u{1fa9}'),
    ('\u{1fa2}', '\u{1faa}'),
    ('\u{1fa3}', '\u{1fab}'),
    ('\u{1fa4}', '\u{1fac}'),
    ('\u{1fa5}', '\u{1fad}'),
    ('\u{1fa6}', '\u{1fae}'),
    ('\u{1fa7}', '\u{1faf}'),
    ('\u{1fb3}', '\u{1fbc}'),
    ('\u{1fc3}', '\u{1fcc}'),
    ('\u{1ff3}', '\u{1ffc}'),
];

/// The one character whose full lower-case mapping is longer than one character: `İ`, the
/// capital I with a dot above of Turkish, whose full mapping is `i` with a combining dot and
/// whose simple mapping is `i` (the same database, field 13).
const LONGER_LOWER: [(char, char); 1] = [('\u{0130}', 'i')];

/// The simple mapping of a character whose full mapping is longer than one, from `table`:
/// the character itself where the database gives none.
fn simple_of_longer(table: &[(char, char)], c: char) -> char {
    table
        .binary_search_by_key(&c, |&(from, _)| from)
        .map_or(c, |at| table[at].1)
}

/// Unicode simple case mapping: the one scalar value a character maps to, so that the length
/// of a text never changes (section 3.8). The standard library gives the full mapping, which
/// is the simple one wherever it is one character; where it is longer, the simple mapping is
/// read from the database's own table, [`LONGER_UPPER`] and [`LONGER_LOWER`].
fn simple_upper(c: char) -> char {
    let mut mapped = c.to_uppercase();
    match (mapped.next(), mapped.next()) {
        (Some(one), None) => one,
        _ => simple_of_longer(&LONGER_UPPER, c),
    }
}

fn simple_lower(c: char) -> char {
    let mut mapped = c.to_lowercase();
    match (mapped.next(), mapped.next()) {
        (Some(one), None) => one,
        _ => simple_of_longer(&LONGER_LOWER, c),
    }
}

fn upper(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    Ok(match text_at(ctx, &args, 0)? {
        None => Value::Na,
        Some(s) => Value::Str(s.chars().map(simple_upper).collect()),
    })
}

fn lower(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    Ok(match text_at(ctx, &args, 0)? {
        None => Value::Na,
        Some(s) => Value::Str(s.chars().map(simple_lower).collect()),
    })
}

/// `n_chars(s)`: the number of Unicode scalar values (code points) in the text, as `len`
/// counts a string (section 3.8, "Unit"); `NA` gives `NA`. Applied row by row to a column it
/// is the length of each value, where `len` of a column is the number of its rows (open
/// decision #165; release 0.9.0, step 31a).
fn n_chars(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    Ok(match text_at(ctx, &args, 0)? {
        None => Value::Na,
        Some(s) => Value::Int(s.chars().count() as i64),
    })
}

/// `trim(s)`: the text without its leading and trailing Unicode white space (the characters
/// with the `White_Space` property, which `char::is_whitespace` tests).
fn trim(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    Ok(match text_at(ctx, &args, 0)? {
        None => Value::Na,
        Some(s) => Value::Str(s.trim().to_string()),
    })
}

fn starts_with(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    Ok(match (text_at(ctx, &args, 0)?, text_at(ctx, &args, 1)?) {
        (Some(s), Some(prefix)) => Value::Bool(s.starts_with(prefix)),
        _ => Value::Na,
    })
}

fn ends_with(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    Ok(match (text_at(ctx, &args, 0)?, text_at(ctx, &args, 1)?) {
        (Some(s), Some(suffix)) => Value::Bool(s.ends_with(suffix)),
        _ => Value::Na,
    })
}

/// `slice(s, start:, len:)`: `len` scalar values from position `start`, counted from 1; what
/// is there when the text ends first. Z0406 without `start:` or `len:`, Z0401 for a start
/// below 1 or a negative length; `NA` in any argument gives `NA`.
fn slice(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    for (i, name) in [(1, "start"), (2, "len")] {
        if args.get(i).is_none() {
            return Err(fail(
                Diagnostic::error("Z0406", format!("`slice` needs `{name}:`"))
                    .in_file(ctx.script)
                    .primary(ctx.callee_span, format!("`{name}:` is missing"))
                    .help("usage: `slice(s, start: 1, len: 3)` for the first three characters"),
            ));
        }
    }
    let text = text_at(ctx, &args, 0)?;
    let start = int_at(ctx, &args, 1)?;
    let len = int_at(ctx, &args, 2)?;
    if let Some(start) = start
        && start < 1
    {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("`start:` of `slice` counts positions from 1, but this is {start}"),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(1), "before the first character")
            .help("the first character is at position 1, as in R's `substr` and Stata's `substr`"),
        ));
    }
    if let Some(len) = len
        && len < 0
    {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("`len:` of `slice` is a number of characters, but this is {len}"),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(2), "a negative length")
            .help("`len: 0` gives the empty text. A length past the end gives what is there"),
        ));
    }
    Ok(match (text, start, len) {
        (Some(s), Some(start), Some(len)) => Value::Str(
            s.chars()
                .skip((start - 1) as usize)
                .take(len as usize)
                .collect(),
        ),
        _ => Value::Na,
    })
}

/// `pad(s, width:, fill: " ")`: the text with `fill` repeated on its left until it is `width`
/// scalar values long; a text already that long or longer is returned as it is. Z0406 without
/// `width:`, Z0401 for a negative width or a fill that is not one character.
fn pad(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    if args.get(1).is_none() {
        return Err(fail(
            Diagnostic::error("Z0406", "`pad` needs `width:`")
                .in_file(ctx.script)
                .primary(ctx.callee_span, "`width:` is missing")
                .help("usage: `pad(s, width: 8)` for eight characters, spaces on the left"),
        ));
    }
    let text = text_at(ctx, &args, 0)?;
    let width = int_at(ctx, &args, 1)?;
    let fill = text_at(ctx, &args, 2)?.unwrap_or(" ");
    if let Some(width) = width
        && width < 0
    {
        return Err(fail(
            Diagnostic::error(
                "Z0401",
                format!("`width:` of `pad` is a number of characters, but this is {width}"),
            )
            .in_file(ctx.script)
            .primary(ctx.span_of(1), "a negative width")
            .help("a width below the text's length leaves the text as it is"),
        ));
    }
    let mut fill_chars = fill.chars();
    let fill_char = match (fill_chars.next(), fill_chars.next()) {
        (Some(c), None) => c,
        _ => {
            return Err(fail(
                Diagnostic::error(
                    "Z0401",
                    format!(
                        "`fill:` of `pad` is one character, but this is {}",
                        if fill.is_empty() {
                            "empty".to_string()
                        } else {
                            format!("{} characters", fill.chars().count())
                        }
                    ),
                )
                .in_file(ctx.script)
                .primary(ctx.span_of(2), "not one character")
                .help("`fill: \"0\"` pads a number with zeros, `fill: \".\"` leads the eye across a table"),
            ));
        }
    };
    Ok(match (text, width) {
        (Some(s), Some(width)) => {
            let have = s.chars().count();
            let want = width as usize;
            if have >= want {
                Value::Str(s.to_string())
            } else {
                let mut out: String = std::iter::repeat_n(fill_char, want - have).collect();
                out.push_str(s);
                Value::Str(out)
            }
        }
        _ => Value::Na,
    })
}

/// `join(list, sep: "")`: the texts of a list put together with `sep` between them; an `NA`
/// item is written as `NA`, as R's `paste` writes it, and an empty list gives the empty text.
fn join(ctx: &mut CallContext<'_>, args: Args) -> Result<Value, Fail> {
    let Some(Value::List(items)) = args.get(0) else {
        return Err(internal(ctx, "a `list` that is not a list"));
    };
    let sep = text_at(ctx, &args, 1)?.unwrap_or("");
    let mut parts: Vec<&str> = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Value::Str(s) => parts.push(s.as_str()),
            Value::Na => parts.push("NA"),
            _ => return Err(internal(ctx, "an item that is not text")),
        }
    }
    Ok(Value::Str(parts.join(sep)))
}

/// The text functions of this step.
pub fn functions() -> Vec<Function> {
    let one_text = |name: &'static str, help: &'static str, body| Function {
        spec: FunctionSpec {
            name,
            package: "text",
            method: false,
            params: vec![ParamSpec::required("s", "Str")],
            rest: None,
            returns: "Str",
            diagnostics: Vec::new(),
            help,
            accuracy: None,
        },
        body,
    };
    let affix = |name: &'static str, second: &'static str, help: &'static str, body| Function {
        spec: FunctionSpec {
            name,
            package: "text",
            method: false,
            params: vec![
                ParamSpec::required("s", "Str"),
                ParamSpec::required(second, "Str"),
            ],
            rest: None,
            returns: "Bool",
            diagnostics: Vec::new(),
            help,
            accuracy: None,
        },
        body,
    };
    vec![
        one_text(
            "upper",
            zeff_registry::help_page!("../help/upper.md"),
            upper,
        ),
        one_text(
            "lower",
            zeff_registry::help_page!("../help/lower.md"),
            lower,
        ),
        one_text("trim", zeff_registry::help_page!("../help/trim.md"), trim),
        Function {
            spec: FunctionSpec {
                name: "n_chars",
                package: "text",
                method: false,
                params: vec![ParamSpec::required("s", "Str")],
                rest: None,
                returns: "Int",
                diagnostics: Vec::new(),
                help: zeff_registry::help_page!("../help/n_chars.md"),
                accuracy: None,
            },
            body: n_chars,
        },
        affix(
            "starts_with",
            "prefix",
            zeff_registry::help_page!("../help/starts_with.md"),
            starts_with,
        ),
        affix(
            "ends_with",
            "suffix",
            zeff_registry::help_page!("../help/ends_with.md"),
            ends_with,
        ),
        Function {
            spec: FunctionSpec {
                name: "slice",
                package: "text",
                method: false,
                params: vec![
                    ParamSpec::required("s", "Str"),
                    ParamSpec::option("start", "Int"),
                    ParamSpec::option("len", "Int"),
                ],
                rest: None,
                returns: "Str",
                diagnostics: vec![
                    DiagnosticDecl::new("Z0406", "start: or len: missing"),
                    DiagnosticDecl::new("Z0401", "start: below 1, or len: below 0"),
                ],
                help: zeff_registry::help_page!("../help/slice.md"),
                accuracy: None,
            },
            body: slice,
        },
        Function {
            spec: FunctionSpec {
                name: "pad",
                package: "text",
                method: false,
                params: vec![
                    ParamSpec::required("s", "Str"),
                    ParamSpec::option("width", "Int"),
                    ParamSpec::option_with_default("fill", "Str", "\" \""),
                ],
                rest: None,
                returns: "Str",
                diagnostics: vec![
                    DiagnosticDecl::new("Z0406", "width: missing"),
                    DiagnosticDecl::new("Z0401", "width: below 0, or fill: not one character"),
                ],
                help: zeff_registry::help_page!("../help/pad.md"),
                accuracy: None,
            },
            body: pad,
        },
        Function {
            spec: FunctionSpec {
                name: "join",
                package: "text",
                method: false,
                params: vec![
                    ParamSpec::required("list", "List<Str>"),
                    ParamSpec::option_with_default("sep", "Str", "\"\""),
                ],
                rest: None,
                returns: "Str",
                diagnostics: Vec::new(),
                help: zeff_registry::help_page!("../help/join.md"),
                accuracy: None,
            },
            body: join,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::{LONGER_LOWER, LONGER_UPPER, simple_lower, simple_upper};

    /// The simple case mappings of the Unicode Character Database, version 17.0.0: a line
    /// for each character that has one, its code, its simple upper-case mapping and its
    /// simple lower-case mapping, in hexadecimal, an empty field where the character maps to
    /// itself (`UnicodeData.txt`, fields 0, 12 and 13).
    const DATABASE: &str = include_str!("../tests/data/simple_case_mapping.txt");

    /// Each character's simple mappings, `(upper, lower)`, from the database.
    fn database() -> std::collections::HashMap<char, (char, char)> {
        let mut mappings = std::collections::HashMap::new();
        for line in DATABASE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let fields: Vec<&str> = line.split(';').collect();
            assert_eq!(fields.len(), 3, "{line}");
            let code = |text: &str| char::from_u32(u32::from_str_radix(text, 16).expect(line));
            let c = code(fields[0]).expect(line);
            let or_itself = |text: &str| {
                if text.is_empty() {
                    c
                } else {
                    code(text).expect(line)
                }
            };
            mappings.insert(c, (or_itself(fields[1]), or_itself(fields[2])));
        }
        mappings
    }

    /// Every Unicode scalar value, upper and lower, gives the database's simple mapping, and a
    /// character the database does not name stays as it is.
    #[test]
    fn every_character_takes_the_databases_simple_mapping() {
        let mappings = database();
        assert!(mappings.len() > 2_900, "{} characters", mappings.len());
        let mut tried = 0;
        for c in (0..=0x10_FFFF_u32).filter_map(char::from_u32) {
            let (upper, lower) = mappings.get(&c).copied().unwrap_or((c, c));
            assert_eq!(simple_upper(c), upper, "upper of U+{:04X}", c as u32);
            assert_eq!(simple_lower(c), lower, "lower of U+{:04X}", c as u32);
            tried += 1;
        }
        assert_eq!(tried, 0x11_0000 - 0x800);
    }

    /// The two tables are sorted, as the search needs, and hold exactly the characters whose
    /// full mapping is longer than one character and whose simple mapping is another.
    #[test]
    fn the_tables_hold_the_longer_mappings_with_a_simple_one() {
        let mappings = database();
        for (table, upper) in [(&LONGER_UPPER[..], true), (&LONGER_LOWER[..], false)] {
            assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0));
            let longer: Vec<(char, char)> = (0..=0x10_FFFF_u32)
                .filter_map(char::from_u32)
                .filter(|&c| {
                    if upper {
                        c.to_uppercase().count() > 1
                    } else {
                        c.to_lowercase().count() > 1
                    }
                })
                .filter_map(|c| {
                    let (u, l) = mappings.get(&c).copied().unwrap_or((c, c));
                    let simple = if upper { u } else { l };
                    (simple != c).then_some((c, simple))
                })
                .collect();
            assert_eq!(table, &longer[..]);
        }
    }
}
