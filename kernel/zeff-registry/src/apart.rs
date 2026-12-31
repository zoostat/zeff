//! Help pages kept apart from the engine's file (open decision #384, point 2; Engine and
//! Project Specification, section 2.1, the WebAssembly row).
//!
//! The engine built for the browser is one file that travels before anything can be run, and
//! the full help pages are a large part of it that a start does not need. A build with the
//! feature `pages-apart` therefore keeps of each page only what a start needs: its title, its
//! Summary (the one line of a card and of a list), its Arguments (the note the editor shows
//! beside each argument) and its References (what `cite` reads), with a mark of the whole
//! page. The whole pages are written by a native build as one file, the help file, which the
//! browser's engine is given after the start. It takes a page only when the page's mark is the
//! one it was built with, so a help file of another build is refused.
//!
//! What is kept is cut out when the engine is compiled, by the `const` functions here, which
//! is why the mark is one the compiler can work out: FNV-1a of 128 bits over the page's bytes.
//! It tells a page of this build from a page of another. It is not a defence against a file
//! written to deceive, which the host's own checksums of what it fetches are for.
//!
//! A native build has the feature off, and [`help_page!`](crate::help_page) is then the page
//! itself, as `include_str!` gave it before.
//!
//! The same is done for the other texts of Help that a start does not need (open decision
//! #481, point 2; release 0.12.0, step 3): the page of an explained code, of which the title
//! is kept, and those that follow it. [`text_apart!`](crate::text_apart) names the parts of
//! such a text that stay, and the help file carries the whole of each after the pages.

use std::fmt;

/// Whether this build keeps its help pages apart.
pub const APART: bool = cfg!(feature = "pages-apart");

/// How a part of a page begins.
const PART: &[u8] = b"\n## ";
const SUMMARY: &[u8] = b"\n## Summary\n";
const ARGUMENTS: &[u8] = b"\n## Arguments\n";
const REFERENCES: &[u8] = b"\n## References\n";
/// The part that ends what is kept of a page: the mark of the whole page, 32 hexadecimal
/// digits on one line. No written page has a part of this name (`parse_help` refuses it).
const WHOLE: &str = "\n## Whole page\n";
const MARK_DIGITS: usize = 32;

/// The mark of a page: FNV-1a of 128 bits over its bytes.
pub const fn mark(page: &str) -> u128 {
    let bytes = page.as_bytes();
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u128;
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        i += 1;
    }
    hash
}

/// Where `needle` first begins in `hay` at or after `from`, or the length of `hay`.
const fn find(hay: &[u8], needle: &[u8], from: usize) -> usize {
    let mut i = from;
    while i + needle.len() <= hay.len() {
        let mut j = 0;
        while j < needle.len() && hay[i + j] == needle[j] {
            j += 1;
        }
        if j == needle.len() {
            return i;
        }
        i += 1;
    }
    hay.len()
}

/// The part under `heading`, from the line break before its heading to the line break before
/// the next part: empty, at the end, when the page has no such part.
const fn part(page: &[u8], heading: &[u8]) -> (usize, usize) {
    let start = find(page, heading, 0);
    if start == page.len() {
        return (start, start);
    }
    (start, find(page, PART, start + 1))
}

/// The parts of a function's page that are kept, in the order they are written out.
const PAGE_PARTS: &[&[u8]] = &[SUMMARY, ARGUMENTS, REFERENCES];

/// How long the kept form of `page` is.
pub const fn kept_len(page: &str) -> usize {
    kept_len_of(page, PAGE_PARTS)
}

/// How long the kept form of a text is that keeps `parts` of it: each a heading as the text
/// writes it between line breaks, `b"\n## Summary\n"`.
pub const fn kept_len_of(page: &str, parts: &[&[u8]]) -> usize {
    let bytes = page.as_bytes();
    let mut length = find(bytes, PART, 0) + WHOLE.len() + MARK_DIGITS + 1;
    let mut i = 0;
    while i < parts.len() {
        let (start, end) = part(bytes, parts[i]);
        length += end - start;
        i += 1;
    }
    length
}

/// Copy `from[start..end]` to `out` at `at`, and say where the copy ends.
const fn copy(from: &[u8], start: usize, end: usize, out: &mut [u8], at: usize) -> usize {
    let mut i = start;
    let mut at = at;
    while i < end {
        out[at] = from[i];
        at += 1;
        i += 1;
    }
    at
}

/// Write the kept form of `page` into `out`, which is [`kept_len`] bytes long: the lines
/// before the first part (the title), the Summary, the Arguments, the References, and the
/// mark of the whole page.
const fn write_kept(page: &str, out: &mut [u8]) {
    write_kept_of(page, PAGE_PARTS, out);
}

/// Write the kept form of a text into `out`, which is [`kept_len_of`] bytes long: the lines
/// before the first part, the parts named, in the order they are named, and the mark of the
/// whole text.
const fn write_kept_of(page: &str, parts: &[&[u8]], out: &mut [u8]) {
    let bytes = page.as_bytes();
    let mut at = copy(bytes, 0, find(bytes, PART, 0), out, 0);
    let mut i = 0;
    while i < parts.len() {
        let (start, end) = part(bytes, parts[i]);
        at = copy(bytes, start, end, out, at);
        i += 1;
    }
    write_mark(page, out, at);
}

/// How long the mark of a whole text is as a kept form ends with it: the heading, the
/// digits and the line break.
pub(crate) const MARK_LEN: usize = WHOLE.len() + MARK_DIGITS + 1;

/// End a kept form in `out` at `at` with the mark of the whole text, `page`: the last
/// [`MARK_LEN`] bytes of `out`.
pub(crate) const fn write_mark(page: &str, out: &mut [u8], at: usize) {
    let mut at = copy(WHOLE.as_bytes(), 0, WHOLE.len(), out, at);
    let hash = mark(page);
    let mut digit = 0;
    while digit < MARK_DIGITS {
        let nibble = ((hash >> (4 * (MARK_DIGITS - 1 - digit))) & 0xf) as u8;
        out[at] = if nibble < 10 {
            b'0' + nibble
        } else {
            b'a' + nibble - 10
        };
        at += 1;
        digit += 1;
    }
    out[at] = b'\n';
    assert!(at + 1 == out.len(), "the kept form is as long as counted");
}

/// The kept form of `page` as the compiler works it out, for [`help_page!`](crate::help_page):
/// `N` is [`kept_len`] of the page, or 0 in a build that keeps its pages whole, which is given
/// nothing.
pub const fn kept<const N: usize>(page: &str) -> [u8; N] {
    let mut out = [0u8; N];
    if N > 0 {
        write_kept(page, &mut out);
    }
    out
}

/// The kept form of `page`, worked out while the engine runs: what the tests compare with,
/// and what a native build makes of a page to try the browser's side.
pub fn kept_text(page: &str) -> String {
    kept_text_of(page, PAGE_PARTS)
}

/// The kept form of a text that keeps `parts`, as the compiler works it out, for
/// [`text_apart!`](crate::text_apart): `N` is [`kept_len_of`] of the text, or 0 in a build
/// that keeps its texts whole, which is given nothing.
pub const fn kept_of<const N: usize>(page: &str, parts: &[&[u8]]) -> [u8; N] {
    let mut out = [0u8; N];
    if N > 0 {
        write_kept_of(page, parts, &mut out);
    }
    out
}

/// The kept form of a text that keeps `parts`, worked out while the engine runs.
pub fn kept_text_of(page: &str, parts: &[&[u8]]) -> String {
    let mut out = vec![0u8; kept_len_of(page, parts)];
    write_kept_of(page, parts, &mut out);
    String::from_utf8(out).expect("a text is cut only at its line breaks")
}

/// What is kept of a page, read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept<'a> {
    /// The title, the Summary, the Arguments and the References, as the page writes them.
    pub text: &'a str,
    /// The mark of the whole page.
    pub mark: u128,
}

/// Read `text` as the kept form of a page, or `None` when it is a whole page.
pub fn read_kept(text: &str) -> Option<Kept<'_>> {
    let at = text.rfind(WHOLE)?;
    let digits = text[at + WHOLE.len()..].strip_suffix('\n')?;
    if digits.len() != MARK_DIGITS || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(Kept {
        text: &text[..=at],
        mark: u128::from_str_radix(digits, 16).ok()?,
    })
}

/// The mark as it is written: 32 hexadecimal digits.
pub fn mark_text(mark: u128) -> String {
    format!("{mark:032x}")
}

/// The help page at `$path`, a path from the file that names it, as `include_str!` takes one:
/// the whole page, or in a build with the feature `pages-apart` what is kept of it.
#[macro_export]
macro_rules! help_page {
    ($path:literal) => {{
        const WHOLE: &str = include_str!($path);
        const LENGTH: usize = if $crate::apart::APART {
            $crate::apart::kept_len(WHOLE)
        } else {
            0
        };
        const KEPT: [u8; LENGTH] = $crate::apart::kept::<LENGTH>(WHOLE);
        const PAGE: &str = if LENGTH == 0 {
            WHOLE
        } else {
            match ::core::str::from_utf8(&KEPT) {
                Ok(text) => text,
                Err(_) => panic!("a help page is cut only at its line breaks"),
            }
        };
        PAGE
    }};
}

/// A text of Help that is no function's page, at `$path` as `include_str!` takes one: the
/// whole text, or in a build with the feature `pages-apart` its lines before the first part,
/// the parts `$parts` names (`&[b"\n## Summary\n"]`, or `&[]` for the title alone) and the mark
/// of the whole.
#[macro_export]
macro_rules! text_apart {
    ($path:literal, $parts:expr) => {{
        const WHOLE: &str = include_str!($path);
        const LENGTH: usize = if $crate::apart::APART {
            $crate::apart::kept_len_of(WHOLE, $parts)
        } else {
            0
        };
        const KEPT: [u8; LENGTH] = $crate::apart::kept_of::<LENGTH>(WHOLE, $parts);
        const TEXT: &str = if LENGTH == 0 {
            WHOLE
        } else {
            match ::core::str::from_utf8(&KEPT) {
                Ok(text) => text,
                Err(_) => panic!("a text is cut only at its line breaks"),
            }
        };
        TEXT
    }};
}

/// The first line of a help file. The number is 2 since release 0.12.0, step 3, from which a
/// file may carry texts after its pages.
pub const FILE_HEAD: &str = "zeff help pages 2\n";

/// One page of a help file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilePage<'a> {
    pub package: &'a str,
    pub name: &'a str,
    pub text: &'a str,
}

/// A text of a help file that is no function's page: its kind (`code`), its name within the
/// kind (`Z0103`), and the whole text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileText<'a> {
    pub kind: &'a str,
    pub name: &'a str,
    pub text: &'a str,
}

/// What a help file holds: the pages of the functions, then the other texts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HelpFile<'a> {
    pub pages: Vec<FilePage<'a>>,
    pub texts: Vec<FileText<'a>>,
}

/// Why a help file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    /// The bytes are not a help file at all.
    NotAHelpFile,
    /// The file ends, or goes wrong, in its page of this number, counted from 1.
    Cut(usize),
    /// This engine has its pages inside.
    PagesInside,
    /// The file has a page of a function, and it is not the page this engine was built with.
    NotThisEngines { package: String, name: String },
    /// The file has no page of a function of this engine.
    Missing { package: String, name: String },
    /// The file has a page of a function this engine does not have.
    Unknown { package: String, name: String },
    /// The file has a text, and it is not the text this engine was built with.
    TextNotThisEngines { kind: String, name: String },
    /// The file has no text of this kind and name, which this engine was built with.
    TextMissing { kind: String, name: String },
    /// The file has a text this engine does not have.
    TextUnknown { kind: String, name: String },
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::NotAHelpFile => write!(f, "this is not a help file of Zeff"),
            FileError::Cut(page) => write!(f, "the help file is cut short in its page {page}"),
            FileError::PagesInside => write!(
                f,
                "this engine has its help pages inside and takes no help file"
            ),
            FileError::NotThisEngines { package, name } => write!(
                f,
                "the help file is of another build of Zeff: its page of `{package}::{name}` is not the page of this engine"
            ),
            FileError::Missing { package, name } => write!(
                f,
                "the help file is of another build of Zeff: it has no page of `{package}::{name}`"
            ),
            FileError::Unknown { package, name } => write!(
                f,
                "the help file is of another build of Zeff: it has a page of `{package}::{name}`, which this engine has not"
            ),
            FileError::TextNotThisEngines { kind, name } => write!(
                f,
                "the help file is of another build of Zeff: its text `{name}` ({kind}) is not the text of this engine"
            ),
            FileError::TextMissing { kind, name } => write!(
                f,
                "the help file is of another build of Zeff: it has no text `{name}` ({kind})"
            ),
            FileError::TextUnknown { kind, name } => write!(
                f,
                "the help file is of another build of Zeff: it has a text `{name}` ({kind}), which this engine has not"
            ),
        }
    }
}

impl std::error::Error for FileError {}

/// A help file of `pages`: [`FILE_HEAD`], then for each page a line `page <package> <name>
/// <bytes>` and the page's text, that many bytes. The file is text throughout.
pub fn write_file<'a>(pages: impl IntoIterator<Item = FilePage<'a>>) -> String {
    write_file_with(pages, [])
}

/// A help file of `pages` and of `texts`: the pages as [`write_file`] writes them, then for
/// each text a line `text <kind> <name> <bytes>` and the text, that many bytes. Neither a kind
/// nor a name has a space in it.
pub fn write_file_with<'a>(
    pages: impl IntoIterator<Item = FilePage<'a>>,
    texts: impl IntoIterator<Item = FileText<'a>>,
) -> String {
    let mut out = String::from(FILE_HEAD);
    for page in pages {
        out.push_str(&format!(
            "page {} {} {}\n",
            page.package,
            page.name,
            page.text.len()
        ));
        out.push_str(page.text);
    }
    for text in texts {
        out.push_str(&format!(
            "text {} {} {}\n",
            text.kind,
            text.name,
            text.text.len()
        ));
        out.push_str(text.text);
    }
    out
}

/// The pages of a help file, in its order; its other texts are left aside.
pub fn read_file(bytes: &[u8]) -> Result<Vec<FilePage<'_>>, FileError> {
    read_whole(bytes).map(|file| file.pages)
}

/// The pages and the other texts of a help file, each in the file's order. `Cut` counts the
/// pages and the texts together, from 1.
pub fn read_whole(bytes: &[u8]) -> Result<HelpFile<'_>, FileError> {
    let text = std::str::from_utf8(bytes).map_err(|_| FileError::NotAHelpFile)?;
    let mut rest = text
        .strip_prefix(FILE_HEAD)
        .ok_or(FileError::NotAHelpFile)?;
    let mut file = HelpFile::default();
    while !rest.is_empty() {
        let cut = FileError::Cut(file.pages.len() + file.texts.len() + 1);
        let (line, after) = rest.split_once('\n').ok_or(cut.clone())?;
        let mut words = line.split(' ');
        let (Some(what), Some(first), Some(name), Some(length), None) = (
            words.next(),
            words.next(),
            words.next(),
            words.next(),
            words.next(),
        ) else {
            return Err(cut);
        };
        let length: usize = length.parse().map_err(|_| cut.clone())?;
        if length > after.len() || !after.is_char_boundary(length) {
            return Err(cut);
        }
        let (held, after) = after.split_at(length);
        match what {
            "page" => file.pages.push(FilePage {
                package: first,
                name,
                text: held,
            }),
            "text" => file.texts.push(FileText {
                kind: first,
                name,
                text: held,
            }),
            _ => return Err(cut),
        }
        rest = after;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# clamp\n\n## Summary\nLimit x to a range\n\n## In brief\n- `clamp(x, 0, 1)` keeps x between 0 and 1.\n\n## Description\nA long text that a start does not need, with é and x̄.\n\n## Arguments\n- x: The number.\n- low: The lower bound,\n  which may be `NA`.\n\n## Value\nA number.\n\n## References\n- none\n\n## See also\nmin, max\n\n## Examples\n> clamp(5, 0, 3)\n3\n";

    #[test]
    fn the_mark_is_fnv_1a_of_128_bits() {
        // The offset basis for nothing, and the published value for the one letter `a`.
        assert_eq!(mark(""), 0x6c62272e07bb014262b821756295c58d);
        assert_eq!(mark("a"), 0xd228cb696f1a8caf78912b704e4a8964);
        assert_ne!(mark("ab"), mark("ba"));
        assert_eq!(mark_text(mark("")), "6c62272e07bb014262b821756295c58d");
        assert_eq!(mark_text(1).len(), 32);
    }

    #[test]
    fn what_is_kept_is_the_title_summary_arguments_references_and_mark() {
        let text = kept_text(PAGE);
        assert_eq!(
            text,
            format!(
                "# clamp\n\n## Summary\nLimit x to a range\n\n## Arguments\n- x: The number.\n- low: The lower bound,\n  which may be `NA`.\n\n## References\n- none\n\n## Whole page\n{}\n",
                mark_text(mark(PAGE))
            )
        );
        let read = read_kept(&text).expect("the kept form reads back");
        assert_eq!(read.mark, mark(PAGE));
        assert!(read.text.ends_with("## References\n- none\n\n"));
        // The compiler's form is the same text.
        const LENGTH: usize = kept_len(PAGE);
        const KEPT: [u8; LENGTH] = kept::<LENGTH>(PAGE);
        assert_eq!(std::str::from_utf8(&KEPT), Ok(text.as_str()));
        // A whole page is not read as a kept one, and neither is a mark of another length.
        assert_eq!(read_kept(PAGE), None);
        assert_eq!(read_kept("# a\n\n## Whole page\nabc\n"), None);
    }

    #[test]
    fn a_page_without_a_part_keeps_the_others() {
        let page =
            "# n\n\n## Summary\nCount\n\n## Description\nText.\n\n## Arguments\n- x: A column.\n";
        assert_eq!(
            kept_text(page),
            format!(
                "# n\n\n## Summary\nCount\n\n## Arguments\n- x: A column.\n\n## Whole page\n{}\n",
                mark_text(mark(page))
            )
        );
    }

    #[test]
    fn the_macro_gives_the_whole_page_in_a_build_that_keeps_it() {
        let page = crate::help_page!("../tests/pages/whole.md");
        if APART {
            assert_eq!(page, kept_text(include_str!("../tests/pages/whole.md")));
        } else {
            assert_eq!(page, include_str!("../tests/pages/whole.md"));
        }
    }

    #[test]
    fn a_text_keeps_its_title_the_parts_named_and_the_mark() {
        let code = "# Z0103: no such function\n\n## Meaning\nA call names a function.\n\n## Fix\nSpell it.\n";
        // The title alone.
        let title = kept_text_of(code, &[]);
        assert_eq!(
            title,
            format!(
                "# Z0103: no such function\n\n## Whole page\n{}\n",
                mark_text(mark(code))
            )
        );
        let read = read_kept(&title).expect("the kept form reads back");
        // What is kept ends with the line break before the mark's heading.
        assert_eq!(read.text, "# Z0103: no such function\n\n");
        assert_eq!(read.mark, mark(code));
        // Parts are written in the order they are named, and one the text has not is nothing.
        let method = "# Robust\n\n## Summary\nOne line.\n\n## Call\nreg(se: robust)\n\n## What it is\nLong.\n";
        assert_eq!(
            kept_text_of(
                method,
                &[b"\n## Summary\n", b"\n## Call\n", b"\n## Words\n"]
            ),
            format!(
                "# Robust\n\n## Summary\nOne line.\n\n## Call\nreg(se: robust)\n\n## Whole page\n{}\n",
                mark_text(mark(method))
            )
        );
        // The compiler's form is the same text, and a function's page is cut as before.
        const PARTS: &[&[u8]] = &[b"\n## Summary\n", b"\n## Call\n"];
        const LENGTH: usize = kept_len_of(
            "# Robust\n\n## Summary\nOne line.\n\n## Call\nreg(se: robust)\n\n## What it is\nLong.\n",
            PARTS,
        );
        const KEPT: [u8; LENGTH] = kept_of::<LENGTH>(
            "# Robust\n\n## Summary\nOne line.\n\n## Call\nreg(se: robust)\n\n## What it is\nLong.\n",
            PARTS,
        );
        assert_eq!(
            std::str::from_utf8(&KEPT),
            Ok(kept_text_of(method, PARTS).as_str())
        );
        assert_eq!(kept_text(PAGE), kept_text_of(PAGE, PAGE_PARTS));
        // The macro gives the whole text in a build that keeps it.
        let text = crate::text_apart!("../tests/pages/whole.md", &[]);
        if APART {
            assert_eq!(
                text,
                kept_text_of(include_str!("../tests/pages/whole.md"), &[])
            );
        } else {
            assert_eq!(text, include_str!("../tests/pages/whole.md"));
        }
    }

    #[test]
    fn a_help_file_carries_texts_after_its_pages() {
        let pages = [FilePage {
            package: "core",
            name: "clamp",
            text: PAGE,
        }];
        let texts = [
            FileText {
                kind: "code",
                name: "Z0103",
                text: "# Z0103: no such function\n\ntext 1 2 3\nand page core clamp 4\n",
            },
            FileText {
                kind: "method",
                name: "linear-regression/robust",
                text: "",
            },
        ];
        let file = write_file_with(pages, texts);
        let read = read_whole(file.as_bytes()).expect("the file reads back");
        assert_eq!(read.pages, pages.to_vec());
        assert_eq!(read.texts, texts.to_vec());
        // The pages alone are what `read_file` gives, and a file without texts is as before.
        assert_eq!(read_file(file.as_bytes()), Ok(pages.to_vec()));
        assert_eq!(write_file(pages), write_file_with(pages, []));
        // Cut inside the first text, which is the file's second holding; a line of no kind.
        let first_text = file.find("text code").unwrap();
        assert_eq!(
            read_whole(&file.as_bytes()[..first_text + 30]),
            Err(FileError::Cut(2))
        );
        assert_eq!(
            read_whole(format!("{FILE_HEAD}note code Z0103 0\n").as_bytes()),
            Err(FileError::Cut(1))
        );
        // A file of the format before texts is no help file of this engine.
        assert_eq!(
            read_whole(b"zeff help pages 1\n"),
            Err(FileError::NotAHelpFile)
        );
    }

    #[test]
    fn a_help_file_reads_back_and_a_damaged_one_is_refused() {
        let pages = [
            FilePage {
                package: "core",
                name: "clamp",
                text: PAGE,
            },
            FilePage {
                package: "data",
                name: "n",
                text: "# n\nwith page 1 2\nin its text and no line break at its end",
            },
        ];
        let file = write_file(pages);
        assert!(file.starts_with("zeff help pages 2\npage core clamp "));
        assert_eq!(read_file(file.as_bytes()), Ok(pages.to_vec()));
        assert_eq!(read_file(FILE_HEAD.as_bytes()), Ok(Vec::new()));
        assert_eq!(read_file(b"# clamp\n"), Err(FileError::NotAHelpFile));
        assert_eq!(read_file(&[0xff, 0xfe]), Err(FileError::NotAHelpFile));
        // Cut short inside the second page, a line that is not a page's, a length that is not
        // a number, and a length that ends inside a letter.
        assert_eq!(
            read_file(&file.as_bytes()[..file.len() - 5]),
            Err(FileError::Cut(2))
        );
        assert_eq!(
            read_file(format!("{FILE_HEAD}pages core clamp 0\n").as_bytes()),
            Err(FileError::Cut(1))
        );
        assert_eq!(
            read_file(format!("{FILE_HEAD}page core clamp many\n").as_bytes()),
            Err(FileError::Cut(1))
        );
        assert_eq!(
            read_file(format!("{FILE_HEAD}page core clamp 1\né").as_bytes()),
            Err(FileError::Cut(1))
        );
        assert_eq!(
            read_file(format!("{FILE_HEAD}page core clamp 3").as_bytes()),
            Err(FileError::Cut(1))
        );
    }
}
