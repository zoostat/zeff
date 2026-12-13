//! Indentation as one types (open decision #376, rule 10; release 0.11.0, step 6): the
//! indentation an editor gives a line after Enter, after a closing bracket typed at the start of
//! a line, and after a dot typed there. Zemp's editor indents each line so and never rewrites
//! the rest of the script; the whole script is formatted only when asked (`formatting`).
//!
//! The rule, as the register words it: after Enter, a new line is one level deeper than its
//! statement when the line above ends with an opening bracket, a comma, an operator or `=`, and
//! when the new line begins with a dot; a closing bracket typed at the start of a line goes back
//! to the indentation of the line that opened it. Where none of these holds, the register says
//! the new line keeps the indentation of the one above; point J of #376 (13 December 2026)
//! reads it as the indentation of the statement or member the line goes on with, so that a new
//! statement after a chain or a formula broken over lines starts where its block's statements
//! start, as `zeff fmt` writes it. A dot typed then puts the line under the chain.
//!
//! The levels are those of the formatter (section 3.5 and the ten rules): four spaces, measured
//! from the line that holds the opening bracket, never lined up under the bracket itself. What a
//! line is inside of is read from the lexer's tokens, so a bracket or a comma inside a string or
//! a comment counts for nothing, and the lexer's own rule (section 3.1) says where a line break
//! ends a statement.

use super::{Documents, Position, Range, Seen, TextEdit, offset};
use crate::fs::FileSystem;
use std::path::Path;
use zeff_syntax::{Token, TokenKind, lex};

/// One level of indentation (section 3.5).
const LEVEL: usize = 4;

/// What, besides Enter, an editor sends to be answered as it is typed: the closing brackets,
/// and the dot that begins a line of a chain.
pub const TYPED: [&str; 4] = [")", "]", "}", "."];

/// The byte at which each line of a text begins, a line ending as the protocol has it: with a
/// line feed, a carriage return and a line feed, or a carriage return alone.
fn line_starts(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut starts = vec![0];
    for (at, &b) in bytes.iter().enumerate() {
        if b == b'\n' || (b == b'\r' && bytes.get(at + 1) != Some(&b'\n')) {
            starts.push(at + 1);
        }
    }
    starts
}

/// The width of the spaces and tabs a line begins with, a tab reaching the next level, and the
/// bytes they take.
fn leading(text: &str, start: usize) -> (usize, usize) {
    let (mut width, mut bytes) = (0, 0);
    for b in text.as_bytes()[start..].iter() {
        match b {
            b' ' => width += 1,
            b'\t' => width = (width / LEVEL + 1) * LEVEL,
            _ => break,
        }
        bytes += 1;
    }
    (width, bytes)
}

/// A bracket that is open where the line begins.
#[derive(Debug, Clone, Copy)]
struct Open {
    /// The indentation of the line that holds the bracket.
    indent: usize,
    /// The indentation of the line on which the member being written inside it began (an
    /// argument, an item, a statement of a block), while one is being written.
    member: Option<usize>,
}

fn opens(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace | TokenKind::LBlock
    )
}

/// Whether a line's text, from its first character that is not a space, begins with the dot of
/// a chain: one dot, not `..` and not the dot of a number. Read from the text, since a dot
/// typed alone at the end of a line is not yet a token the lexer can read.
fn begins_with_dot(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next() == Some('.') && chars.next().is_none_or(|c| c != '.' && !c.is_ascii_digit())
}

fn closes(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace
    )
}

/// The indentation of a line by rule 10: the width it should begin with, or `None` where the
/// rule says nothing of it (a closing bracket no bracket opened, a dot at the very start).
///
/// `line` is the line to indent and `first` the first token on it, where it has one; the line's
/// own text does not count, except that a line beginning with a closing bracket or with a dot is
/// placed by it.
fn indentation(text: &str, starts: &[usize], tokens: &[Token], line: usize) -> Option<usize> {
    let cut = starts[line];
    let next = starts.get(line + 1).copied().unwrap_or(text.len());
    let indent_at = |byte: usize| {
        let at = starts.partition_point(|&start| start <= byte) - 1;
        leading(text, starts[at]).0
    };
    let first = tokens
        .iter()
        .find(|token| token.span.start >= cut && token.kind != TokenKind::Newline)
        .filter(|token| token.span.start < next && token.kind != TokenKind::Eof)
        .map(|token| &token.kind);
    let dot = begins_with_dot(&text[cut + leading(text, cut).1..]);

    // The brackets open where the line begins, the outermost being the script itself, whose
    // members are its statements.
    let mut stack = vec![Open {
        indent: 0,
        member: None,
    }];
    // The last token before the line, and whether a line break that ends a statement came
    // after it: kept back until the next token, since a dot that begins the line takes it back.
    let mut last: Option<&TokenKind> = None;
    let mut ended = false;
    for token in tokens.iter().take_while(|token| token.span.start < cut) {
        match &token.kind {
            TokenKind::Newline => {
                ended = true;
                continue;
            }
            TokenKind::Eof => continue,
            _ => {}
        }
        let top = stack.len() - 1;
        if std::mem::take(&mut ended) {
            stack[top].member = None;
        }
        last = Some(&token.kind);
        if closes(&token.kind) {
            if stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        if token.kind == TokenKind::Comma {
            stack[top].member = None;
            continue;
        }
        if stack[top].member.is_none() {
            stack[top].member = Some(indent_at(token.span.start));
        }
        if opens(&token.kind) {
            stack.push(Open {
                indent: indent_at(token.span.start),
                member: None,
            });
        }
    }
    let outermost = stack.len() == 1;
    let top = stack.last_mut()?;
    if ended && !dot {
        top.member = None;
    }
    // Where a member of the innermost bracket begins: one level in from its line.
    let inside = if outermost { 0 } else { top.indent + LEVEL };

    if first.is_some_and(closes) {
        return (!outermost).then_some(top.indent);
    }
    if dot {
        return match top.member {
            Some(member) => Some(member + LEVEL),
            None => (!outermost).then_some(inside),
        };
    }
    match last {
        Some(kind) if opens(kind) || *kind == TokenKind::Comma => Some(inside),
        Some(kind) if kind.continues_line() => Some(top.member.unwrap_or(inside) + LEVEL),
        _ => Some(top.member.unwrap_or(inside)),
    }
}

/// The change that indents a line as it is typed, where it needs one: after Enter (`typed` a
/// line break), the line the cursor is on; after a closing bracket or a dot typed as the first
/// thing on its line, that line. `at` is the cursor's place after the typing, as the protocol
/// sends it. The change replaces the spaces the line begins with, and nothing else.
pub fn indent_as_typed(text: &str, at: Position, typed: &str) -> Option<TextEdit> {
    let starts = line_starts(text);
    let line = usize::try_from(at.line).ok()?;
    let start = *starts.get(line)?;
    let (_, spaces) = leading(text, start);
    match typed {
        "\n" | "\r\n" | "\r" => {
            if line == 0 {
                return None;
            }
        }
        _ if TYPED.contains(&typed) => {
            // The character just typed, with nothing but spaces before it on its line.
            let end = offset(text, at);
            let begins = end.checked_sub(typed.len())?;
            if begins != start + spaces || text.get(begins..end) != Some(typed) {
                return None;
            }
        }
        _ => return None,
    }
    let lexed = lex("document.zeff", text);
    let first = lexed
        .tokens
        .iter()
        .find(|token| token.span.start >= start + spaces && token.kind != TokenKind::Newline);
    // A dot that begins a number or a `..`, a bracket inside a comment: not what the rule is
    // about.
    let wanted = match typed {
        ")" => Some(TokenKind::RParen),
        "]" => Some(TokenKind::RBracket),
        "}" => Some(TokenKind::RBrace),
        _ => None,
    };
    if let Some(wanted) = wanted {
        if first.map(|token| (&token.kind, token.span.start)) != Some((&wanted, start + spaces)) {
            return None;
        }
    } else if typed == "." && !begins_with_dot(&text[start + spaces..]) {
        return None;
    }
    let width = indentation(text, &starts, &lexed.tokens, line)?;
    let wanted = " ".repeat(width);
    if text[start..start + spaces] == wanted {
        return None;
    }
    Some(TextEdit {
        range: Range {
            start: Position {
                line: at.line,
                character: 0,
            },
            end: Position {
                line: at.line,
                character: u32::try_from(spaces).ok()?,
            },
        },
        text: wanted,
    })
}

/// The changes an editor is asked to make as a character is typed in an open document (the
/// protocol's `textDocument/onTypeFormatting`): at most one, the indentation of the line by
/// rule 10 of #376. None where the document cannot be read.
pub fn on_type_formatting(
    disk: &dyn FileSystem,
    open: &Documents,
    path: &Path,
    at: Position,
    typed: &str,
) -> Vec<TextEdit> {
    let seen = Seen { disk, open };
    let Ok(text) = seen.read_to_string(path) else {
        return Vec::new();
    };
    indent_as_typed(&text, at, typed).into_iter().collect()
}
