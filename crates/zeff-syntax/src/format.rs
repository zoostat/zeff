//! The formatter behind `zeff fmt` (Language Reference, section 3.5; release 0.7.0, step 31a;
//! the ten rules of open decision #376 from release 0.11.0, step 4): one style, with no
//! settings. A script is parsed and written again from its tree, so the spacing is the
//! style's whatever was typed; the literals, the names and the comments are taken from the
//! text as they were written.
//!
//! The layout:
//!
//! - Four spaces a level, lines of at most 100 characters where the code allows it.
//! - The formatter decides where a statement breaks: a line break typed inside a statement
//!   is not kept, so the same code has one layout however it was typed. Three signals keep a
//!   layout open: a line break right after an opening bracket keeps the members one to a
//!   line; a line begun with `.` keeps the chain one step to a line; a comment inside a
//!   construct keeps it open.
//! - A call too long for its line has its arguments on the following lines, one to a line,
//!   four spaces in, a comma after the last and the closing bracket on a line of its own.
//!   Mappings, records and the parameters of a function follow the same rule. Nothing is
//!   lined up under a bracket.
//! - A list of plain names, numbers or strings too long for its line is filled: as many to
//!   a line as fit, four spaces in.
//! - A chain has one `.method()` to a line, the dot first, four spaces in, when it does not
//!   fit, when it is the value of a statement and has three methods or more, or when the
//!   author began a line with a dot. One method on a name keeps to the line of the name,
//!   and its call is broken.
//! - A long expression breaks after an operator, never before one, the rest one level
//!   deeper than its first line.
//! - A block is `{`, its statements four spaces in, and `}`; a block of one statement that
//!   the author did not open stays on its line while it fits.
//! - The arms of a `case` written one to a line have their arrows aligned; the lines of a
//!   model block have their operators aligned.
//! - A comment on a line of its own keeps its line, at the indentation of what follows it.
//!   A comment at the end of a line starts at column 55, or two spaces after the code where
//!   the code reaches further.
//! - Blank lines are kept as written, two at most; none starts or ends a block.
//! - CRLF becomes LF, trailing spaces go, and the file ends with one line break.
//!
//! A script that does not parse is not formatted. What is written is parsed again and held
//! to the tree and the comments of what was read; a difference is an internal error and the
//! text is left alone.

use crate::ast::{
    Arg, Arm, ArmBody, BinaryOp, Block, DagDeclaration, DagLine, DagNode, EdgeKind, Else, Expr,
    ExprKind, FnDef, FormulaOp, Ident, Item, ModelLine, Path, RecordField, Script, Stmt, StmtKind,
    Type, TypeKind, UnaryOp,
};
use crate::lexer::lex;
use crate::parser::parse;
use zeff_diagnostics::{Diagnostics, Span};

/// The longest line the formatter writes where the code can be broken.
pub const WIDTH: usize = 100;

/// The spaces of one level of indentation.
pub const INDENT: usize = 4;

/// Where a comment at the end of a line starts, counted from 0: column 55.
pub const COMMENT_COLUMN: usize = 54;

/// The most blank lines kept between two statements.
pub const BLANK_LINES: usize = 2;

/// The methods from which the chain that is the value of a statement is a pipeline, written
/// one method to a line even where it would fit.
pub const PIPELINE: usize = 3;

/// Why a script was not formatted.
#[derive(Debug, Clone)]
pub enum Unformatted {
    /// The script does not parse: what the parser found.
    Syntax(Diagnostics),
    /// The formatter wrote something that does not read back as the script it was given: a
    /// fault of the formatter, with what differed.
    Internal(String),
}

/// A `//` comment of the source: where it stands, and its text from the two slashes on,
/// without the spaces at its end.
#[derive(Debug, Clone)]
struct Comment {
    start: usize,
    end: usize,
    text: String,
}

/// The comments of a script, in order: every `//` comment that is not a documentation line,
/// the pragmas among them. They lie in the gaps between the tokens.
fn comments(file: &str, text: &str) -> Vec<Comment> {
    let lexed = lex(file, text);
    let mut found = Vec::new();
    let mut at = 0;
    let scan = |from: usize, to: usize, found: &mut Vec<Comment>| {
        let gap = &text[from..to];
        let mut offset = 0;
        while let Some(place) = gap[offset..].find("//") {
            let start = from + offset + place;
            let rest = &text[start..to];
            let line = rest.find('\n').map_or(rest, |end| &rest[..end]);
            let written = line.trim_end();
            found.push(Comment {
                start,
                end: start + written.len(),
                text: written.to_string(),
            });
            offset += place + line.len();
        }
    };
    for token in &lexed.tokens {
        if token.span.start >= at {
            scan(at, token.span.start, &mut found);
            at = token.span.end.max(at);
        }
    }
    if at < text.len() {
        scan(at, text.len(), &mut found);
    }
    found
}

/// The width of a piece of text on the page: its characters.
fn width(text: &str) -> usize {
    text.chars().count()
}

/// How many times a script is written before the formatter gives up on its settling.
const PASSES: usize = 4;

/// The script formatted, or why it is not.
///
/// The script is written, and what was written is written again until it no longer changes:
/// a formatted script is one that the formatter leaves as it is, and where the author's
/// lines leave a choice (a call closed on a line of its own, a comment in the middle of a
/// line) the first writing may still be a step from it.
pub fn format(file: &str, text: &str) -> Result<String, Unformatted> {
    let mut written = once(file, text)?;
    for _ in 0..PASSES {
        let again = once(file, &written)?;
        if again == written {
            return Ok(written);
        }
        written = again;
    }
    Err(Unformatted::Internal(
        "the formatted script does not settle".to_string(),
    ))
}

/// The script written once in the one style, and checked against the script given.
fn once(file: &str, text: &str) -> Result<String, Unformatted> {
    let parsed = parse(file, text);
    if parsed.diagnostics.has_errors() {
        return Err(Unformatted::Syntax(parsed.diagnostics));
    }
    let found = comments(file, text);
    // A pragma at the end of a line belongs to the statement that begins on that line, and
    // is written at the end of that statement's first line however the statement is laid out.
    let pinned: Vec<(usize, usize)> = parsed
        .allows
        .iter()
        .filter(|allow| {
            let line = text[..allow.span.start]
                .rfind('\n')
                .map_or(0, |end| end + 1);
            !text[line..allow.span.start].trim().is_empty()
        })
        .map(|allow| (allow.span.start, allow.statement.start))
        .collect();
    let mut printer = Printer::new(text, &found, &pinned);
    printer.script(&parsed.script);
    let written = printer.finish();
    // What was written is read again: the same tree, the same documentation lines, the same
    // comments in the same order, the same warnings allowed.
    let again = parse(file, &written);
    if again.diagnostics.has_errors() {
        return Err(Unformatted::Internal(
            "the formatted script does not parse".to_string(),
        ));
    }
    if crate::sexp::script(&again.script) != crate::sexp::script(&parsed.script) {
        return Err(Unformatted::Internal(
            "the formatted script has another tree".to_string(),
        ));
    }
    if docs(&again.script) != docs(&parsed.script) {
        return Err(Unformatted::Internal(
            "the formatted script has other documentation lines".to_string(),
        ));
    }
    let kept = comments(file, &written);
    if !kept
        .iter()
        .map(|comment| &comment.text)
        .eq(found.iter().map(|comment| &comment.text))
    {
        return Err(Unformatted::Internal(
            "the formatted script has other comments".to_string(),
        ));
    }
    if allowed(&written, &kept, &again.allows) != allowed(text, &found, &parsed.allows) {
        return Err(Unformatted::Internal(
            "the formatted script allows other warnings".to_string(),
        ));
    }
    Ok(written)
}

/// What the pragmas of a script allow, and on which statements. A statement is named by its
/// text less its spaces, its commas and its comments, which are all that the formatter may
/// change in it: a pragma that came to stand on another statement is seen.
fn allowed(
    text: &str,
    comments: &[Comment],
    allows: &[crate::Allow],
) -> Vec<(String, String, String)> {
    allows
        .iter()
        .map(|allow| {
            let (from, to) = (allow.statement.start, allow.statement.end.min(text.len()));
            let mut statement = String::new();
            let mut at = from;
            for comment in comments {
                if comment.start >= at && comment.end <= to {
                    statement.push_str(&text[at..comment.start]);
                    at = comment.end;
                }
            }
            if at < to {
                statement.push_str(&text[at..to]);
            }
            statement.retain(|c| !c.is_whitespace() && c != ',');
            (allow.code.clone(), allow.reason.clone(), statement)
        })
        .collect()
}

/// The documentation lines of the functions of a script, in order.
fn docs(script: &Script) -> Vec<&str> {
    script
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fn(def) => Some(def.doc.iter().map(|line| line.text.as_str())),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The writer of a formatted script: the text so far, where the line being written stands,
/// and the comments not yet written.
#[derive(Clone)]
struct Printer<'a> {
    text: &'a str,
    comments: &'a [Comment],
    /// The pragmas written at the ends of lines: where each begins, and where the statement
    /// it belongs to begins.
    pinned: &'a [(usize, usize)],
    /// The next comment to write.
    next: usize,
    out: String,
    /// The column the next character goes to.
    col: usize,
    /// The indentation of the line being written.
    indent: usize,
    /// Whether nothing has been written on the line yet: its indentation is written with
    /// its first character, so that an empty line has no spaces.
    fresh: bool,
    /// The comment to write at the end of the line being written.
    trailing: Option<String>,
    /// Whether the line being written is a comment on a line of its own: whatever its last
    /// character, nothing more may be written on it.
    comment_line: bool,
    /// The widest line of code written, comments at the ends of lines left out.
    widest: usize,
    /// The characters that follow, on its last line, what is being written: a comma, a
    /// closing bracket, an operator. What is written on one line leaves room for them.
    reserve: usize,
}

impl<'a> Printer<'a> {
    fn new(text: &'a str, comments: &'a [Comment], pinned: &'a [(usize, usize)]) -> Printer<'a> {
        Printer {
            text,
            comments,
            pinned,
            next: 0,
            out: String::new(),
            col: 0,
            indent: 0,
            fresh: true,
            trailing: None,
            comment_line: false,
            widest: 0,
            reserve: 0,
        }
    }

    // ----- writing -----

    fn put(&mut self, piece: &str) {
        if piece.is_empty() {
            return;
        }
        if self.fresh {
            for _ in 0..self.indent {
                self.out.push(' ');
            }
            self.fresh = false;
        }
        // A dot never meets a dot: the lone `.` of a formula followed by a step or a range
        // would read as another token (`. .name` is not `..name`).
        if piece.starts_with('.') && self.out.ends_with('.') {
            self.out.push(' ');
            self.col += 1;
        }
        self.out.push_str(piece);
        self.col += width(piece);
    }

    /// End the line, with the comment that waits for its end, and begin another at `indent`.
    fn line(&mut self, indent: usize) {
        self.end_line();
        self.out.push('\n');
        self.col = indent;
        self.indent = indent;
        self.fresh = true;
        self.comment_line = false;
    }

    fn end_line(&mut self) {
        self.widest = self.widest.max(self.col);
        if let Some(comment) = self.trailing.take() {
            if self.fresh {
                // Nothing on the line but the comment.
                self.put(&comment);
            } else {
                let at = if self.col + 2 <= COMMENT_COLUMN {
                    COMMENT_COLUMN
                } else {
                    self.col + 2
                };
                while self.col < at {
                    self.out.push(' ');
                    self.col += 1;
                }
                self.out.push_str(&comment);
            }
        }
    }

    fn finish(mut self) -> String {
        // Comments that found no place of their own follow the last line, each on its line.
        while self.next < self.comments.len() {
            let text = self.comments[self.next].text.clone();
            self.next += 1;
            if !self.out.is_empty() || !self.fresh {
                self.line(0);
            }
            self.put(&text);
        }
        self.end_line();
        let mut written = self.out;
        while written.ends_with('\n') {
            written.pop();
        }
        if !written.is_empty() {
            written.push('\n');
        }
        written
    }

    /// A copy that writes apart, from where this one stands: a layout is tried on it and
    /// taken with [`Printer::take`], or left.
    fn apart(&self) -> Printer<'a> {
        Printer {
            out: String::new(),
            widest: 0,
            ..self.clone()
        }
    }

    fn take(&mut self, tried: Printer<'a>) {
        self.out.push_str(&tried.out);
        self.next = tried.next;
        self.col = tried.col;
        self.indent = tried.indent;
        self.fresh = tried.fresh;
        self.comment_line = tried.comment_line;
        self.trailing = tried.trailing;
        self.widest = self.widest.max(tried.widest);
    }

    /// Whether everything written on this copy fits the page, with what follows it on
    /// its last line.
    fn fits(&self) -> bool {
        self.widest.max(self.col + self.reserve) <= WIDTH
    }

    /// Whether a piece written on one line fits what is left of the line being written.
    fn room(&self, piece: &str) -> bool {
        self.col + width(piece) + self.reserve <= WIDTH
    }

    /// Write something that `reserve` characters follow on its last line.
    fn reserving(&mut self, reserve: usize, write: impl FnOnce(&mut Printer<'a>)) {
        let outer = std::mem::replace(&mut self.reserve, reserve);
        write(self);
        self.reserve = outer;
    }

    // ----- the source -----

    fn source(&self, span: Span) -> &'a str {
        &self.text[span.start..span.end]
    }

    fn ident(&self, ident: &Ident) -> &'a str {
        self.source(ident.span)
    }

    fn path(&self, path: &Path) -> String {
        path.segments
            .iter()
            .map(|segment| self.ident(segment))
            .collect::<Vec<_>>()
            .join("::")
    }

    /// Whether the source has a line break between two places.
    fn broken(&self, from: usize, to: usize) -> bool {
        from < to && self.text[from..to].contains('\n')
    }

    /// Whether a comment not yet written stands between two places.
    fn commented(&self, from: usize, to: usize) -> bool {
        self.comments[self.next..]
            .iter()
            .any(|comment| comment.start >= from && comment.start < to)
    }

    /// Where the first opening brace within a piece of the source ends: `case {`, `model {`
    /// and `dag {` have theirs after the word.
    fn brace(&self, span: Span) -> usize {
        self.text[span.start..span.end]
            .find('{')
            .map_or(span.start, |at| span.start + at + 1)
    }

    // ----- comments -----

    /// Write the comments that stand before `place`, each on a line of its own at `indent`,
    /// the writer being at the start of a line; the line after the last is begun.
    fn comments_before(&mut self, place: usize, indent: usize) {
        while let Some(comment) = self.comments.get(self.next) {
            if comment.start >= place {
                break;
            }
            let text = comment.text.clone();
            self.next += 1;
            self.put(&text);
            self.line(indent);
        }
    }

    /// Take the comment that follows `place` on its line of the source, if there is one, to
    /// the end of the line being written.
    fn comment_after(&mut self, place: usize) {
        self.comment_within(place, usize::MAX);
    }

    /// As [`Printer::comment_after`], for a comment that starts before `limit`: a member of
    /// a bracket does not take the comment written after the closing bracket, which is of
    /// the line the bracket closes on.
    fn comment_within(&mut self, place: usize, limit: usize) {
        if self.trailing.is_some() {
            return;
        }
        // Between the two there may be a comma, a closing bracket or an operator, but
        // nothing that is written for itself: a comment after a later piece of the line is
        // that piece's.
        let apart = |between: &str| {
            between.chars().any(|c| {
                c.is_alphanumeric() || matches!(c, '_' | '"' | '`' | '(' | '[' | '{' | '\n')
            })
        };
        if let Some(comment) = self.comments.get(self.next)
            && comment.start >= place
            && comment.start < limit
            && !apart(&self.text[place..comment.start])
        {
            self.trailing = Some(comment.text.clone());
            self.next += 1;
        }
    }

    /// Write the comments that stand before `limit` and have found no place, each on a
    /// line of its own at `indent`: those before a closing bracket.
    fn comments_left(&mut self, limit: usize, indent: usize) {
        while let Some(comment) = self.comments.get(self.next) {
            if comment.start >= limit {
                break;
            }
            let text = comment.text.clone();
            self.next += 1;
            self.line(indent);
            self.put(&text);
            self.comment_line = true;
        }
    }

    /// At the start of a statement: the pragma written at the end of its first line, if it
    /// has one, waits for the end of the line now begun.
    fn pragma_of(&mut self, statement: usize) {
        if self.trailing.is_none()
            && let Some(comment) = self.comments.get(self.next)
            && self.pinned.contains(&(comment.start, statement))
        {
            self.trailing = Some(comment.text.clone());
            self.next += 1;
        }
    }

    // ----- a sequence of lines: statements, the lines of a model or of a graph -----

    /// Begin the line of the next thing of a sequence: the first of a block follows its
    /// brace with no blank line, the first of a script begins it, and any other keeps the
    /// blank lines of the source before it, two at most.
    fn next_line(&mut self, first: bool, top: bool, before: usize, start: usize, indent: usize) {
        if first {
            if !top {
                self.line(indent);
            }
            return;
        }
        let breaks = self.text[before..start.max(before)]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count();
        self.line(indent);
        for _ in 0..breaks.saturating_sub(1).min(BLANK_LINES) {
            self.end_line();
            self.out.push('\n');
        }
    }

    /// Write the things of a sequence, each on its line at `indent`, with the comments
    /// among them: `things` are the places where each starts and ends in the source, and
    /// `write` writes one. `from` is where the sequence begins in the source and `to` where
    /// it ends; `top` is the script itself, whose first line begins the file.
    fn sequence(
        &mut self,
        things: &[(usize, usize)],
        (from, to): (usize, usize),
        indent: usize,
        top: bool,
        mut write: impl FnMut(&mut Printer<'a>, usize),
    ) {
        let mut first = true;
        let mut before = from;
        // A comment on the line of the opening brace stays there.
        if !top {
            self.comment_after(from);
        }
        let lone =
            |printer: &mut Printer<'a>, limit: usize, first: &mut bool, before: &mut usize| {
                while let Some(comment) = printer.comments.get(printer.next) {
                    if comment.start >= limit {
                        break;
                    }
                    let (start, end, text) = (comment.start, comment.end, comment.text.clone());
                    printer.next += 1;
                    printer.next_line(*first, top, *before, start, indent);
                    printer.put(&text);
                    printer.comment_line = true;
                    *first = false;
                    *before = end;
                }
            };
        for (at, (start, end)) in things.iter().enumerate() {
            lone(self, *start, &mut first, &mut before);
            self.next_line(first, top, before, *start, indent);
            write(self, at);
            self.comment_after(*end);
            first = false;
            before = *end;
        }
        lone(self, to, &mut first, &mut before);
    }

    // ----- the script -----

    fn script(&mut self, script: &Script) {
        let things: Vec<(usize, usize)> = script
            .items
            .iter()
            .map(|item| match item {
                Item::Use(used) => (used.span.start, used.span.end),
                Item::Fn(def) => (def.span.start, def.span.end),
                Item::Statement(stmt) => (stmt.span.start, stmt.span.end),
            })
            .collect();
        let end = self.text.len();
        self.sequence(&things, (0, end), 0, true, |printer, at| {
            match &script.items[at] {
                Item::Use(used) => {
                    printer.pragma_of(used.span.start);
                    let path = printer.path(&used.path);
                    printer.put("use ");
                    printer.put(&path);
                }
                Item::Fn(def) => printer.function(def),
                Item::Statement(stmt) => printer.statement(stmt),
            }
        });
    }

    fn function(&mut self, def: &FnDef) {
        let indent = self.indent;
        for doc in &def.doc {
            self.put("///");
            if !doc.text.is_empty() {
                self.put(" ");
                self.put(&doc.text);
            }
            self.line(indent);
        }
        self.pragma_of(def.span.start);
        self.put("fn ");
        self.put(self.ident(&def.name));
        let params: Vec<String> = def
            .params
            .iter()
            .map(|param| {
                let mut written = format!("{}: {}", self.ident(&param.name), self.ty(&param.ty));
                if let Some(default) = &param.default {
                    written.push_str(" = ");
                    written.push_str(
                        &self
                            .flat(default)
                            .unwrap_or_else(|| self.source(default.span).to_string()),
                    );
                }
                written
            })
            .collect();
        let one_line = format!("({})", params.join(", "));
        let after = format!(" -> {} {{", self.ty(&def.ret));
        // The parameters lie between the name and the type of the result.
        let (from, to) = (def.name.span.end, def.ret.span.start);
        let open = def
            .params
            .first()
            .is_some_and(|first| self.broken(from, first.name.span.start))
            || self.commented(from, to);
        if params.is_empty() || (!open && self.col + width(&one_line) + width(&after) <= WIDTH) {
            self.put(&one_line);
        } else {
            // One parameter to a line, four spaces in, as the arguments of a call.
            self.put("(");
            for (param, written) in def.params.iter().zip(&params) {
                self.line(indent + INDENT);
                self.comments_before(param.name.span.start, indent + INDENT);
                self.put(written);
                self.put(",");
                let end = param
                    .default
                    .as_ref()
                    .map_or(param.ty.span.end, |default| default.span.end);
                self.comment_within(end, to);
            }
            let close = self.text[from..to].rfind(')').map_or(to, |at| from + at);
            self.comments_left(close, indent + INDENT);
            self.line(indent);
            self.put(")");
        }
        self.put(" -> ");
        let ret = self.ty(&def.ret);
        self.put(&ret);
        self.put(" ");
        self.indent = indent;
        self.block(&def.body);
    }

    fn ty(&self, ty: &Type) -> String {
        match &ty.kind {
            TypeKind::Named { path, args } => {
                let mut written = self.path(path);
                if !args.is_empty() {
                    written.push('<');
                    written.push_str(
                        &args
                            .iter()
                            .map(|arg| self.ty(arg))
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                    written.push('>');
                }
                written
            }
            TypeKind::Nullable(inner) => format!("{}?", self.ty(inner)),
            TypeKind::Words(words) => words
                .iter()
                .map(|word| self.ident(word))
                .collect::<Vec<_>>()
                .join(" | "),
            TypeKind::Fn { params, rest, ret } => {
                let mut inside: Vec<String> = params.iter().map(|param| self.ty(param)).collect();
                if *rest {
                    inside.push("..".to_string());
                }
                format!("Fn({}) -> {}", inside.join(", "), self.ty(ret))
            }
            TypeKind::Record(fields) => format!(
                "{{{}}}",
                fields
                    .iter()
                    .map(|(name, ty)| format!("{}: {}", self.ident(name), self.ty(ty)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    // ----- statements and blocks -----

    fn statement(&mut self, stmt: &Stmt) {
        self.pragma_of(stmt.span.start);
        match &stmt.kind {
            StmtKind::Let { name, value } => {
                self.put("let ");
                self.put(self.ident(name));
                self.put(" = ");
                self.value(value);
            }
            StmtKind::For(looped) => {
                self.put("for ");
                self.put(self.ident(&looped.var));
                self.put(" in ");
                self.reserving(2, |printer| printer.expr(&looped.iter));
                self.put(" ");
                self.block(&looped.body);
            }
            StmtKind::Return(value) => {
                self.put("return");
                if let Some(value) = value {
                    self.put(" ");
                    self.value(value);
                }
            }
            StmtKind::Break => self.put("break"),
            StmtKind::Continue => self.put("continue"),
            StmtKind::Expr(value) => self.value(value),
        }
    }

    /// The value of a statement. A chain of three methods or more is a pipeline there, and
    /// is written one method to a line even where it would fit on one, so that it reads
    /// from top to bottom (rule 6 of open decision #376).
    fn value(&mut self, e: &Expr) {
        if methods(e) >= PIPELINE {
            self.chain(e, true);
        } else {
            self.expr(e);
        }
    }

    fn flat_statement(&self, stmt: &Stmt) -> Option<String> {
        // A pipeline is never written on one line.
        if let StmtKind::Let { value, .. } | StmtKind::Return(Some(value)) | StmtKind::Expr(value) =
            &stmt.kind
            && methods(value) >= PIPELINE
        {
            return None;
        }
        Some(match &stmt.kind {
            StmtKind::Let { name, value } => {
                format!("let {} = {}", self.ident(name), self.flat(value)?)
            }
            StmtKind::For(looped) => format!(
                "for {} in {} {}",
                self.ident(&looped.var),
                self.flat(&looped.iter)?,
                self.flat_block(&looped.body)?
            ),
            StmtKind::Return(None) => "return".to_string(),
            StmtKind::Return(Some(value)) => format!("return {}", self.flat(value)?),
            StmtKind::Break => "break".to_string(),
            StmtKind::Continue => "continue".to_string(),
            StmtKind::Expr(value) => self.flat(value)?,
        })
    }

    /// A block on one line, `{}` or `{ statement }`, unless the author opened it with a line
    /// break right after its brace or wrote a comment inside it.
    fn flat_block(&self, block: &Block) -> Option<String> {
        if self.commented(block.span.start, block.span.end)
            || block
                .statements
                .first()
                .is_some_and(|first| self.broken(block.span.start, first.span.start))
        {
            return None;
        }
        match block.statements.as_slice() {
            [] => Some("{}".to_string()),
            [only] => Some(format!("{{ {} }}", self.flat_statement(only)?)),
            _ => None,
        }
    }

    fn block(&mut self, block: &Block) {
        if let Some(flat) = self.flat_block(block)
            && self.room(&flat)
        {
            self.put(&flat);
            return;
        }
        self.open_block(block);
    }

    /// The closing brace of a block written over several lines: on a line of its own. A line
    /// may not end with the lone `.` of a formula (the parser refuses it), so after one the
    /// brace stays on its line, where the script given had it. A comment that ends in a full
    /// stop is no such line: a brace written after it would be part of the comment (until
    /// release 0.10.0, step 49, a block whose last line was such a comment was refused with
    /// an internal error, which the fuzzing job found on 10 December 2026).
    fn close(&mut self, base: usize) {
        if !self.fresh && !self.comment_line && self.out.ends_with('.') {
            self.put(" }");
            self.indent = base;
        } else {
            self.line(base);
            self.put("}");
        }
    }

    /// A block over several lines, a statement to a line; an empty one stays `{}`.
    fn open_block(&mut self, block: &Block) {
        if block.statements.is_empty() && !self.commented(block.span.start, block.span.end) {
            self.put("{}");
            return;
        }
        let base = self.indent;
        self.put("{");
        let things: Vec<(usize, usize)> = block
            .statements
            .iter()
            .map(|stmt| (stmt.span.start, stmt.span.end))
            .collect();
        // The statements lie between the two braces.
        let inside = (block.span.start + 1, block.span.end.saturating_sub(1));
        // A value that begins with a minus sign may stand directly after `{` on its line and
        // nowhere else in a block (section 3.1; Z0305; open decision #273). Such a first
        // statement therefore stays on the line of the brace, and the statements after it
        // take a line each. The formatter changes the layout and never the script, so it
        // cannot put the value in brackets.
        if let Some(first) = block.statements.first()
            && matches!(first.kind, StmtKind::Expr(_))
            && self.source(first.span).starts_with('-')
        {
            self.indent = base + INDENT;
            self.put(" ");
            self.statement(first);
            let after = (first.span.end, inside.1);
            self.sequence(&things[1..], after, base + INDENT, false, |printer, at| {
                printer.statement(&block.statements[at + 1]);
            });
            self.close(base);
            return;
        }
        self.sequence(&things, inside, base + INDENT, false, |printer, at| {
            printer.statement(&block.statements[at]);
        });
        self.close(base);
    }

    // ----- expressions on one line -----

    /// An expression on one line, with the spacing of the style; `None` where one of the
    /// three signals keeps it open: a line break right after an opening bracket, a line
    /// begun with a dot, a comment inside it. Any other line break the author typed counts
    /// for nothing.
    fn flat(&self, e: &Expr) -> Option<String> {
        if self.commented(e.span.start, e.span.end) {
            return None;
        }
        Some(match &e.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Na
            | ExprKind::Inf
            | ExprKind::Dot => self.source(e.span).to_string(),
            ExprKind::Name(path) => self.path(path),
            ExprKind::Call { callee, args } => {
                format!(
                    "{}({})",
                    self.path(callee),
                    self.flat_args(args, callee.span.end)?
                )
            }
            ExprKind::Method {
                receiver,
                name,
                args,
            } => {
                if self.broken(receiver.span.end, name.span.start) {
                    return None;
                }
                format!(
                    "{}({})",
                    beside(&self.flat(receiver)?, &format!(".{}", self.path(name))),
                    self.flat_args(args, name.span.end)?
                )
            }
            ExprKind::Field { receiver, name } => {
                if self.broken(receiver.span.end, name.span.start) {
                    return None;
                }
                beside(&self.flat(receiver)?, &format!(".{}", self.ident(name)))
            }
            ExprKind::Index { receiver, index } => {
                format!("{}[{}]", self.flat(receiver)?, self.flat(index)?)
            }
            ExprKind::Unary { op, operand } => format!(
                "{}{}",
                match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                },
                self.flat(operand)?
            ),
            ExprKind::Binary { op, lhs, rhs } => {
                let (left, right) = (self.flat(lhs)?, self.flat(rhs)?);
                if tight(*op) {
                    beside(&beside(&left, op.symbol()), &right)
                } else {
                    format!("{left} {} {right}", op.symbol())
                }
            }
            ExprKind::As { operand, label } => {
                format!("{} as {}", self.flat(operand)?, self.ident(label))
            }
            ExprKind::Formula { op, lhs, rhs } => match lhs {
                Some(lhs) => format!("{} {} {}", self.flat(lhs)?, op.symbol(), self.flat(rhs)?),
                None => format!("{} {}", op.symbol(), self.flat(rhs)?),
            },
            ExprKind::Paren(inner) => format!("({})", self.flat(inner)?),
            ExprKind::List(items) => {
                // A list of plain items has no open form to keep: it is on one line or filled.
                if !items.iter().all(plain)
                    && items
                        .first()
                        .is_some_and(|first| self.broken(e.span.start, first.span.start))
                {
                    return None;
                }
                format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|item| self.flat(item))
                        .collect::<Option<Vec<_>>>()?
                        .join(", ")
                )
            }
            ExprKind::Mapping(pairs) => {
                if pairs
                    .first()
                    .is_some_and(|(key, _)| self.broken(e.span.start, key.span.start))
                {
                    return None;
                }
                format!(
                    "[{}]",
                    pairs
                        .iter()
                        .map(|(key, value)| Some(format!(
                            "{} => {}",
                            self.flat(key)?,
                            self.flat(value)?
                        )))
                        .collect::<Option<Vec<_>>>()?
                        .join(", ")
                )
            }
            ExprKind::Record(fields) => {
                if fields.first().is_some_and(|first| {
                    let start = match first {
                        RecordField::Named { name, .. } => name.span.start,
                        RecordField::Spread(value) => value.span.start,
                    };
                    self.broken(e.span.start, start)
                }) {
                    return None;
                }
                format!(
                    "{{{}}}",
                    fields
                        .iter()
                        .map(|field| self.flat_field(field))
                        .collect::<Option<Vec<_>>>()?
                        .join(", ")
                )
            }
            ExprKind::ListFor(looped) => format!(
                "[for {} in {} {}]",
                self.ident(&looped.var),
                self.flat(&looped.iter)?,
                self.flat_block(&looped.body)?
            ),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let mut written = format!("if {} {}", self.flat(cond)?, self.flat_block(then)?);
                match otherwise.as_deref() {
                    None => {}
                    Some(Else::If(next)) => {
                        written.push_str(" else ");
                        written.push_str(&self.flat(next)?);
                    }
                    Some(Else::Block(block)) => {
                        written.push_str(" else ");
                        written.push_str(&self.flat_block(block)?);
                    }
                }
                written
            }
            ExprKind::Case { arms }
                if arms
                    .first()
                    .is_some_and(|first| self.broken(self.brace(e.span), first.span.start)) =>
            {
                return None;
            }
            ExprKind::Case { arms } => format!(
                "case {{ {} }}",
                arms.iter()
                    .map(|arm| {
                        let pattern = match &arm.pattern {
                            Some(pattern) => self.flat(pattern)?,
                            None => "_".to_string(),
                        };
                        let body = match &arm.body {
                            ArmBody::Expr(body) => self.flat(body)?,
                            ArmBody::Block(block) => self.flat_block(block)?,
                        };
                        Some(format!("{pattern} => {body}"))
                    })
                    .collect::<Option<Vec<_>>>()?
                    .join(", ")
            ),
            ExprKind::Model(lines) => match lines.as_slice() {
                [] => "model {}".to_string(),
                [only] => {
                    let start = match only {
                        ModelLine::Formula(formula) => formula.span.start,
                        ModelLine::Define { name, .. } => name.span.start,
                    };
                    if self.broken(self.brace(e.span), start) {
                        return None;
                    }
                    format!("model {{ {} }}", self.flat_model_line(only)?)
                }
                _ => return None,
            },
            ExprKind::Dag(lines) => match lines.as_slice() {
                [] => "dag {}".to_string(),
                [only] => {
                    let open = self.brace(e.span);
                    let start = dag_names(only).first().map_or(open, |name| name.span.start);
                    if self.broken(open, start) {
                        return None;
                    }
                    format!("dag {{ {} }}", self.dag_line(only))
                }
                _ => return None,
            },
            ExprKind::FnLiteral { params, body } => format!(
                "fn({}) {}",
                params
                    .iter()
                    .map(|param| match &param.ty {
                        Some(ty) => format!("{}: {}", self.ident(&param.name), self.ty(ty)),
                        None => self.ident(&param.name).to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                self.flat(body)?
            ),
        })
    }

    /// The arguments of a call on one line; `open` is where their bracket is looked for.
    fn flat_args(&self, args: &[Arg], open: usize) -> Option<String> {
        if args.first().is_some_and(|first| {
            let start = match first {
                Arg::Positional(value) => value.span.start,
                Arg::Named { name, .. } | Arg::Define { name, .. } => name.span.start,
                Arg::Spread(value) => value.span.start.saturating_sub(2),
            };
            self.broken(open, start)
        }) {
            return None;
        }
        Some(
            args.iter()
                .map(|arg| self.flat_arg(arg))
                .collect::<Option<Vec<_>>>()?
                .join(", "),
        )
    }

    fn flat_arg(&self, arg: &Arg) -> Option<String> {
        Some(match arg {
            Arg::Positional(value) => self.flat(value)?,
            Arg::Named { name, value } => format!("{}: {}", self.ident(name), self.flat(value)?),
            Arg::Define { name, value } => format!("{} = {}", self.ident(name), self.flat(value)?),
            Arg::Spread(value) => beside("..", &self.flat(value)?),
        })
    }

    fn flat_field(&self, field: &RecordField) -> Option<String> {
        Some(match field {
            RecordField::Named { name, value } => {
                format!("{}: {}", self.ident(name), self.flat(value)?)
            }
            RecordField::Spread(value) => beside("..", &self.flat(value)?),
        })
    }

    fn flat_model_line(&self, line: &ModelLine) -> Option<String> {
        Some(match line {
            ModelLine::Formula(formula) => self.flat(formula)?,
            ModelLine::Define { name, value } => {
                format!("{} := {}", self.ident(name), self.flat(value)?)
            }
        })
    }

    fn dag_line(&self, line: &DagLine) -> String {
        match line {
            DagLine::Edges { nodes, edges } => {
                let mut written = String::new();
                for (at, node) in nodes.iter().enumerate() {
                    if at > 0 {
                        written.push_str(match edges.get(at - 1) {
                            Some(EdgeKind::Bidirected) => " <-> ",
                            Some(EdgeKind::Undirected) => " -- ",
                            _ => " -> ",
                        });
                    }
                    match node {
                        DagNode::Single(name) => written.push_str(self.ident(name)),
                        DagNode::Group(names) => {
                            written.push('[');
                            written.push_str(
                                &names
                                    .iter()
                                    .map(|name| self.ident(name))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            );
                            written.push(']');
                        }
                    }
                }
                written
            }
            DagLine::Declare { kind, names } => format!(
                "{} {}",
                match kind {
                    DagDeclaration::Latent => "latent",
                    DagDeclaration::Selected => "selected",
                },
                names
                    .iter()
                    .map(|name| self.ident(name))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    // ----- expressions over several lines -----

    fn expr(&mut self, e: &Expr) {
        if let Some(flat) = self.flat(e)
            && self.room(&flat)
        {
            self.put(&flat);
            return;
        }
        match &e.kind {
            ExprKind::Method { .. } | ExprKind::Field { .. } | ExprKind::Index { .. } => {
                self.chain(e, false);
            }
            ExprKind::Call { callee, args } => {
                let name = self.path(callee);
                self.put(&name);
                let open = callee.span.end;
                self.arguments(args, open, e.span.end);
            }
            ExprKind::Unary { op, operand } => {
                self.put(match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                });
                self.expr(operand);
            }
            ExprKind::Binary { .. } => self.binary(e),
            ExprKind::As { operand, label } => {
                let after = self.reserve + 4 + width(self.ident(label));
                self.reserving(after, |printer| printer.expr(operand));
                self.put(" as ");
                self.put(self.ident(label));
            }
            ExprKind::Formula { op, lhs, rhs } => {
                if let Some(lhs) = lhs {
                    self.reserving(1 + width(op.symbol()), |printer| printer.expr(lhs));
                    self.put(" ");
                }
                self.put(op.symbol());
                self.put(" ");
                self.expr(rhs);
            }
            ExprKind::Paren(inner) => {
                self.put("(");
                self.reserving(self.reserve + 1, |printer| printer.expr(inner));
                self.put(")");
            }
            ExprKind::List(items) => {
                let members: Vec<Member<'_>> = items.iter().map(Member::Value).collect();
                self.members(("[", "]"), &members, e.span, items.iter().all(plain));
            }
            ExprKind::Mapping(pairs) => {
                let members: Vec<Member<'_>> = pairs
                    .iter()
                    .map(|(key, value)| Member::Pair(key, value))
                    .collect();
                self.members(("[", "]"), &members, e.span, false);
            }
            ExprKind::Record(fields) => {
                let members: Vec<Member<'_>> = fields
                    .iter()
                    .map(|field| match field {
                        RecordField::Named { name, value } => Member::Named(name, value),
                        RecordField::Spread(value) => Member::Spread(value),
                    })
                    .collect();
                self.members(("{", "}"), &members, e.span, false);
            }
            ExprKind::ListFor(looped) => {
                self.put("[for ");
                self.put(self.ident(&looped.var));
                self.put(" in ");
                self.reserving(2, |printer| printer.expr(&looped.iter));
                self.put(" ");
                self.reserving(self.reserve + 1, |printer| printer.block(&looped.body));
                self.put("]");
            }
            ExprKind::If { .. } => self.branches(e),
            ExprKind::Case { arms } => self.case(arms, e.span),
            ExprKind::Model(lines) => self.model(lines, e.span),
            ExprKind::Dag(lines) => self.dag(lines, e.span),
            ExprKind::FnLiteral { params, body } => {
                let params = params
                    .iter()
                    .map(|param| match &param.ty {
                        Some(ty) => format!("{}: {}", self.ident(&param.name), self.ty(ty)),
                        None => self.ident(&param.name).to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                self.put("fn(");
                self.put(&params);
                self.put(") ");
                self.expr(body);
            }
            // What cannot be broken is written as it is, however long.
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Na
            | ExprKind::Inf
            | ExprKind::Dot => {
                let written = self.source(e.span);
                self.put(written);
            }
            ExprKind::Name(path) => {
                let written = self.path(path);
                self.put(&written);
            }
        }
    }

    /// A chain: what it starts from, and each step applied to it (rules 6 and 9 of open
    /// decision #376). It has each `.method()` on its own line, four spaces in, when the
    /// author began a line with a dot, when it is a pipeline (the value of a statement, with
    /// three methods or more), or when it does not fit on one line. One method on a name is
    /// the exception to the last: it keeps to the line of the name, and its call is broken.
    fn chain(&mut self, e: &Expr, pipeline: bool) {
        let mut steps: Vec<&Expr> = Vec::new();
        let mut root = e;
        while let ExprKind::Method { receiver, .. }
        | ExprKind::Field { receiver, .. }
        | ExprKind::Index { receiver, .. } = &root.kind
        {
            steps.push(root);
            root = receiver;
        }
        steps.reverse();
        // Where each step is written in the source: after what it is applied to.
        let place = |step: &Expr| -> (usize, usize) {
            match &step.kind {
                ExprKind::Method { receiver, name, .. } => (receiver.span.end, name.span.start),
                ExprKind::Field { receiver, name } => (receiver.span.end, name.span.start),
                ExprKind::Index { receiver, index } => (receiver.span.end, index.span.start),
                _ => (step.span.start, step.span.start),
            }
        };
        let count = methods(e);
        let by_author = steps.iter().any(|step| {
            let (from, to) = place(step);
            !matches!(step.kind, ExprKind::Index { .. })
                && (self.broken(from, to) || self.commented(from, to))
        });
        let forced = by_author || (pipeline && count >= PIPELINE);
        if !forced
            && let Some(flat) = self.flat(e)
            && self.room(&flat)
        {
            self.put(&flat);
            return;
        }
        let lone = count <= 1
            && matches!(
                root.kind,
                ExprKind::Name(_)
                    | ExprKind::Int(_)
                    | ExprKind::Float(_)
                    | ExprKind::Str(_)
                    | ExprKind::Bool(_)
                    | ExprKind::Na
                    | ExprKind::Inf
                    | ExprKind::Dot
            );
        let outer = self.reserve;
        let base = self.indent + INDENT;
        let before = self.out.len();
        self.reserving(0, |printer| printer.expr(root));
        // A step is never hung on the last line of what took several lines to write: a call
        // broken before the chain begins closes at the start of the statement, and the chain
        // goes on four spaces in.
        let split = forced || !lone || self.out[before..].contains('\n');
        self.comment_after(root.span.end);
        for (at, step) in steps.iter().enumerate() {
            let (_, name_at) = place(step);
            // A line may not end with a dot (Z0312): a step that follows the lone `.` of a
            // formula stays on the line of that dot, as `. .name`, and the chain is split from
            // the step after it.
            let split = split && !self.out.ends_with('.');
            let after = self.tail(&steps[at + 1..], split, outer);
            match &step.kind {
                ExprKind::Method { name, args, .. } => {
                    if split {
                        self.line(base);
                        self.comments_before(name_at, base);
                    }
                    let written = self.path(name);
                    self.put(".");
                    self.put(&written);
                    self.reserving(after, |printer| {
                        printer.arguments(args, name.span.end, step.span.end);
                    });
                }
                ExprKind::Field { name, .. } => {
                    if split {
                        self.line(base);
                        self.comments_before(name_at, base);
                    }
                    self.put(".");
                    self.put(self.ident(name));
                }
                ExprKind::Index { index, .. } => {
                    self.put("[");
                    self.reserving(after + 1, |printer| printer.expr(index));
                    self.put("]");
                }
                _ => {}
            }
            self.comment_after(step.span.end);
        }
    }

    /// The characters that follow a step of a chain on its line: the steps written on the
    /// same line after it and, where the chain ends on that line, what follows the chain.
    fn tail(&self, rest: &[&Expr], split: bool, outer: usize) -> usize {
        let mut reserve = 0;
        for step in rest {
            match &step.kind {
                ExprKind::Index { index, .. } => match self.flat(index) {
                    Some(index) => reserve += width(&index) + 2,
                    None => return reserve,
                },
                ExprKind::Field { name, .. } if !split => reserve += 1 + width(self.ident(name)),
                _ => return reserve,
            }
        }
        reserve + outer
    }

    /// The arguments of a call, with their parentheses: `open` is where the opening one is
    /// looked for in the source and `close` where the call ends.
    fn arguments(&mut self, args: &[Arg], open: usize, close: usize) {
        let members: Vec<Member<'_>> = args
            .iter()
            .map(|arg| match arg {
                Arg::Positional(value) => Member::Value(value),
                Arg::Named { name, value } => Member::Named(name, value),
                Arg::Define { name, value } => Member::Define(name, value),
                Arg::Spread(value) => Member::Spread(value),
            })
            .collect();
        self.members(("(", ")"), &members, Span::new(open, close), false);
    }

    /// The members of a call, a list, a mapping or a record, between their brackets, which
    /// lie within `span` of the source (rules 3 to 5 of open decision #376). On one line
    /// where they fit and the author did not keep them open; otherwise each on a line of its
    /// own four spaces in, a comma after the last, the closing bracket on its own line.
    /// `fill` is a list of plain names, numbers or strings: too long for its line it is
    /// filled, as many to a line as fit, and a line break after its bracket keeps nothing.
    fn members(
        &mut self,
        (open, close): (&str, &str),
        members: &[Member<'_>],
        span: Span,
        fill: bool,
    ) {
        if members.is_empty() {
            self.put(open);
            self.put(close);
            return;
        }
        let first = members[0].start();
        // Where the closing bracket stands.
        let end = span.end.saturating_sub(close.len());
        // The signals: a line break right after the opening bracket, a comment inside.
        let commented = self.commented(span.start, span.end);
        let kept_open = !fill && self.broken(span.start, first);
        if !commented && !kept_open {
            let flats: Option<Vec<String>> = members
                .iter()
                .map(|member| self.flat_member(member))
                .collect();
            if let Some(flats) = &flats {
                let one_line = format!("{open}{}{close}", flats.join(", "));
                if self.room(&one_line) {
                    self.put(&one_line);
                    return;
                }
                if fill {
                    self.filled((open, close), flats);
                    return;
                }
            } else if let Some(hugged) = self.hugged((open, close), members) {
                self.take(hugged);
                return;
            }
        }
        // One to a line, four spaces in, the closing bracket on its own line.
        let base = self.indent;
        self.put(open);
        // A comment on the line of the opening bracket stays there.
        let before = &self.text[span.start..first];
        if let Some(at) = before.find(open)
            && before[..at].trim().is_empty()
        {
            self.comment_within(span.start + at + open.len(), end);
        }
        for member in members {
            self.line(base + INDENT);
            self.comments_before(member.start(), base + INDENT);
            self.reserving(1, |printer| printer.member(member));
            self.put(",");
            self.comment_within(member.end(), end);
        }
        self.comments_left(end, base + INDENT);
        self.line(base);
        self.put(close);
    }

    /// A list of plain items too long for its line: as many to a line as fit, four spaces
    /// in, a comma after the last and the closing bracket on its own line.
    fn filled(&mut self, (open, close): (&str, &str), items: &[String]) {
        let base = self.indent;
        self.put(open);
        self.line(base + INDENT);
        for item in items {
            if !self.fresh {
                // The item and its comma after a space.
                if self.col + width(item) + 2 > WIDTH {
                    self.line(base + INDENT);
                } else {
                    self.put(" ");
                }
            }
            self.put(item);
            self.put(",");
        }
        self.line(base);
        self.put(close);
    }

    /// Members whose last opens a block that runs over several lines, the others beside it
    /// on the line of the opening bracket: `wages.add(age_group = case {`, the arms, `})`.
    /// `None` where the last member is no such thing, where another member cannot be
    /// written on one line, or where the line of the opening bracket would be too long.
    fn hugged(&self, (open, close): (&str, &str), members: &[Member<'_>]) -> Option<Printer<'a>> {
        let (last, others) = members.split_last()?;
        if !hugs(last.value()) {
            return None;
        }
        let flats: Vec<String> = others
            .iter()
            .map(|member| self.flat_member(member))
            .collect::<Option<_>>()?;
        let mut tried = self.apart();
        tried.put(open);
        for flat in &flats {
            tried.put(flat);
            tried.put(", ");
        }
        let lines = tried.out.matches('\n').count();
        tried.reserving(self.reserve + width(close), |printer| printer.member(last));
        tried.put(close);
        // The block opens on the line of the bracket and closes at its indentation.
        let opened = tried.out.matches('\n').count() > lines;
        (opened && tried.indent == self.indent && tried.fits()).then_some(tried)
    }

    fn flat_member(&self, member: &Member<'_>) -> Option<String> {
        Some(match member {
            Member::Value(value) => self.flat(value)?,
            Member::Named(name, value) => format!("{}: {}", self.ident(name), self.flat(value)?),
            Member::Define(name, value) => {
                format!("{} = {}", self.ident(name), self.flat(value)?)
            }
            Member::Spread(value) => beside("..", &self.flat(value)?),
            Member::Pair(key, value) => format!("{} => {}", self.flat(key)?, self.flat(value)?),
        })
    }

    fn member(&mut self, member: &Member<'_>) {
        match member {
            Member::Value(value) => self.expr(value),
            Member::Named(name, value) => {
                self.put(self.ident(name));
                self.put(": ");
                self.expr(value);
            }
            Member::Define(name, value) => {
                self.put(self.ident(name));
                self.put(" = ");
                self.expr(value);
            }
            Member::Spread(value) => {
                self.put("..");
                self.expr(value);
            }
            Member::Pair(key, value) => {
                self.expr(key);
                self.put(" => ");
                self.expr(value);
            }
        }
    }

    /// An expression of operators that does not fit its line, or that the author broke: it
    /// breaks after an operator, the lines that follow four spaces in.
    fn binary(&mut self, e: &Expr) {
        let ExprKind::Binary { op, .. } = &e.kind else {
            return;
        };
        if tight(*op) {
            // `^`, `:` and `..` hold their two sides together.
            let ExprKind::Binary { lhs, rhs, .. } = &e.kind else {
                return;
            };
            self.reserving(width(op.symbol()), |printer| printer.expr(lhs));
            self.put(op.symbol());
            self.expr(rhs);
            return;
        }
        // The operands of one level, from the left: `a + b - c` is three.
        let level = rank(*op);
        let mut operands: Vec<(Option<BinaryOp>, &Expr)> = Vec::new();
        let mut left = e;
        while let ExprKind::Binary { op, lhs, rhs } = &left.kind {
            if rank(*op) != level || tight(*op) {
                break;
            }
            operands.push((Some(*op), rhs));
            left = lhs;
        }
        operands.push((None, left));
        operands.reverse();
        let base = self.indent + INDENT;
        let outer = self.reserve;
        // What follows an operand on its line: the operator of the next, or what follows
        // the whole expression.
        let after = |at: usize| -> usize {
            operands
                .get(at + 1)
                .and_then(|(op, _)| *op)
                .map_or(outer, |op| 1 + width(op.symbol()))
        };
        let mut before = operands[0].1.span.end;
        self.reserving(after(0), |printer| printer.expr(operands[0].1));
        // Each operand after the first carries the operator written before it. A line break
        // the author typed is not kept: an operand goes to the next line when it does not
        // fit, and when a comment stands before it.
        for (at, (op, operand)) in operands.iter().enumerate().skip(1) {
            let symbol = op.map_or("", BinaryOp::symbol);
            self.comment_after(before);
            self.put(" ");
            self.put(symbol);
            let reserve = after(at);
            let split = self.trailing.is_some()
                || self.commented(before, operand.span.start)
                || self
                    .flat(operand)
                    .is_none_or(|flat| self.col + 1 + width(&flat) + reserve > WIDTH);
            if split {
                self.line(base);
                self.comments_before(operand.span.start, base);
            } else {
                self.put(" ");
            }
            self.reserving(reserve, |printer| printer.expr(operand));
            before = operand.span.end;
        }
    }

    /// An `if` that is not written on one line: each of its blocks, to the last `else`, is
    /// written over several lines, so that the branches read alike.
    fn branches(&mut self, e: &Expr) {
        let ExprKind::If {
            cond,
            then,
            otherwise,
        } = &e.kind
        else {
            self.expr(e);
            return;
        };
        self.put("if ");
        self.reserving(2, |printer| printer.expr(cond));
        self.put(" ");
        self.open_block(then);
        match otherwise.as_deref() {
            None => {}
            Some(Else::If(next)) => {
                self.put(" else ");
                self.branches(next);
            }
            Some(Else::Block(block)) => {
                self.put(" else ");
                self.open_block(block);
            }
        }
    }

    /// A `case` over several lines: an arm to a line, the arrows aligned.
    fn case(&mut self, arms: &[Arm], span: Span) {
        let base = self.indent;
        let patterns: Vec<Option<String>> = arms
            .iter()
            .map(|arm| match &arm.pattern {
                Some(pattern) => self.flat(pattern),
                None => Some("_".to_string()),
            })
            .collect();
        let widest = patterns
            .iter()
            .flatten()
            .map(|pattern| width(pattern))
            .max()
            .unwrap_or(0);
        self.put("case {");
        let things: Vec<(usize, usize)> = arms
            .iter()
            .map(|arm| (arm.span.start, arm.span.end))
            .collect();
        let inside = (self.brace(span), span.end.saturating_sub(1));
        self.sequence(&things, inside, base + INDENT, false, |printer, at| {
            let arm = &arms[at];
            match (&patterns[at], &arm.pattern) {
                (Some(pattern), _) => {
                    printer.put(pattern);
                    for _ in width(pattern)..widest {
                        printer.put(" ");
                    }
                }
                (None, Some(pattern)) => printer.expr(pattern),
                (None, None) => printer.put("_"),
            }
            printer.put(" => ");
            printer.reserving(1, |printer| match &arm.body {
                ArmBody::Expr(body) => printer.expr(body),
                ArmBody::Block(block) => printer.block(block),
            });
            printer.put(",");
        });
        self.close(base);
    }

    /// A model block: a line to a line, the operators aligned.
    fn model(&mut self, lines: &[ModelLine], span: Span) {
        let base = self.indent;
        // What stands before the operator of each line, where it fits on one line.
        let lefts: Vec<Option<String>> = lines
            .iter()
            .map(|line| match line {
                ModelLine::Formula(Expr {
                    kind: ExprKind::Formula { lhs: Some(lhs), .. },
                    ..
                }) => self.flat(lhs),
                ModelLine::Define { name, .. } => Some(self.ident(name).to_string()),
                ModelLine::Formula(_) => None,
            })
            .collect();
        let widest = lefts
            .iter()
            .flatten()
            .map(|left| width(left))
            .max()
            .unwrap_or(0);
        self.put("model {");
        let things: Vec<(usize, usize)> = lines
            .iter()
            .map(|line| match line {
                ModelLine::Formula(formula) => (formula.span.start, formula.span.end),
                ModelLine::Define { name, value } => (name.span.start, value.span.end),
            })
            .collect();
        let inside = (self.brace(span), span.end.saturating_sub(1));
        self.sequence(&things, inside, base + INDENT, false, |printer, at| {
            let pad = |printer: &mut Printer<'a>, left: &str| {
                printer.put(left);
                for _ in width(left)..widest {
                    printer.put(" ");
                }
            };
            match (&lines[at], &lefts[at]) {
                (
                    ModelLine::Formula(Expr {
                        kind: ExprKind::Formula { op, rhs, .. },
                        ..
                    }),
                    Some(left),
                ) => {
                    pad(printer, left);
                    printer.put(" ");
                    printer.put(FormulaOp::symbol(*op));
                    printer.put(" ");
                    printer.expr(rhs);
                }
                (ModelLine::Define { value, .. }, Some(left)) => {
                    pad(printer, left);
                    printer.put(" := ");
                    printer.expr(value);
                }
                (ModelLine::Formula(formula), _) => printer.expr(formula),
                (ModelLine::Define { name, value }, None) => {
                    printer.put(printer.ident(name));
                    printer.put(" := ");
                    printer.expr(value);
                }
            }
        });
        self.close(base);
    }

    /// A graph: a line to a line.
    fn dag(&mut self, lines: &[DagLine], span: Span) {
        let base = self.indent;
        self.put("dag {");
        let open = self.brace(span);
        // A line starts at its first name; a declaration's word stands just before it.
        let things: Vec<(usize, usize)> = lines
            .iter()
            .map(|line| {
                let names = dag_names(line);
                let start = names.first().map_or(open, |name| name.span.start);
                let end = names.last().map_or(start, |name| name.span.end);
                // A group closes with its bracket, which is of the line too.
                let end = match self.text[end..span.end].find(['\n', '/']) {
                    Some(more) if self.text[end..end + more].contains(']') => {
                        end + self.text[end..end + more].rfind(']').map_or(0, |at| at + 1)
                    }
                    _ => end,
                };
                (start, end)
            })
            .collect();
        let inside = (open, span.end.saturating_sub(1));
        self.sequence(&things, inside, base + INDENT, false, |printer, at| {
            let written = printer.dag_line(&lines[at]);
            printer.put(&written);
        });
        self.close(base);
    }
}

/// A member of a call, a list, a mapping or a record.
enum Member<'e> {
    Value(&'e Expr),
    /// `name: value`
    Named(&'e Ident, &'e Expr),
    /// `name = value`
    Define(&'e Ident, &'e Expr),
    /// `..value`
    Spread(&'e Expr),
    /// `key => value`
    Pair(&'e Expr, &'e Expr),
}

impl<'e> Member<'e> {
    fn value(&self) -> &'e Expr {
        match self {
            Member::Value(value)
            | Member::Named(_, value)
            | Member::Define(_, value)
            | Member::Spread(value)
            | Member::Pair(_, value) => value,
        }
    }

    fn start(&self) -> usize {
        match self {
            Member::Value(value) => value.span.start,
            Member::Named(name, _) | Member::Define(name, _) => name.span.start,
            // The two dots stand just before the value.
            Member::Spread(value) => value.span.start.saturating_sub(2),
            Member::Pair(key, _) => key.span.start,
        }
    }

    fn end(&self) -> usize {
        match self {
            Member::Value(value)
            | Member::Named(_, value)
            | Member::Define(_, value)
            | Member::Spread(value)
            | Member::Pair(_, value) => value.span.end,
        }
    }
}

/// The names of a line of a graph, in the order they are written.
fn dag_names(line: &DagLine) -> Vec<&Ident> {
    match line {
        DagLine::Edges { nodes, .. } => nodes
            .iter()
            .flat_map(|node| match node {
                DagNode::Single(name) => vec![name],
                DagNode::Group(names) => names.iter().collect(),
            })
            .collect(),
        DagLine::Declare { names, .. } => names.iter().collect(),
    }
}

/// How many methods the chain that an expression is has: `a.b().c.d()[1]` has two.
fn methods(e: &Expr) -> usize {
    let mut count = 0;
    let mut at = e;
    loop {
        match &at.kind {
            ExprKind::Method { receiver, .. } => {
                count += 1;
                at = receiver;
            }
            ExprKind::Field { receiver, .. } | ExprKind::Index { receiver, .. } => at = receiver,
            _ => return count,
        }
    }
}

/// Whether an item of a list is plain: a name, a number, a string, `NA`, `Inf`, `true` or
/// `false`, a number with its sign, or a range of two of these (`eng1..eng6`). A list of
/// plain items is filled where it is too long for its line (rule 5 of open decision #376).
fn plain(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(_)
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Str(_)
        | ExprKind::Bool(_)
        | ExprKind::Na
        | ExprKind::Inf => true,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => matches!(
            operand.kind,
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Inf
        ),
        ExprKind::Binary {
            op: BinaryOp::Range,
            lhs,
            rhs,
        } => {
            let atom = |e: &Expr| {
                matches!(
                    e.kind,
                    ExprKind::Name(_) | ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_)
                )
            };
            atom(lhs) && atom(rhs)
        }
        _ => false,
    }
}

/// Whether a member that cannot be written on one line opens on the line of its bracket
/// and closes at that line's indentation, so that the members before it may stay beside
/// it: a `case`, a model, a graph, an `if`, a list built by a loop, a list, a mapping, a
/// record, and a function literal whose body is one of these.
fn hugs(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Case { .. }
        | ExprKind::Model(_)
        | ExprKind::Dag(_)
        | ExprKind::If { .. }
        | ExprKind::ListFor(_)
        | ExprKind::List(_)
        | ExprKind::Mapping(_)
        | ExprKind::Record(_) => true,
        ExprKind::FnLiteral { body, .. } => hugs(body),
        _ => false,
    }
}

/// The operators written without spaces round them: `^`, `:` and `..`.
/// Two pieces written one after the other, apart where a dot would meet a dot: the lone `.`
/// of a formula beside a step, a range or a spread would read as another token.
fn beside(left: &str, right: &str) -> String {
    if left.ends_with('.') && right.starts_with('.') {
        format!("{left} {right}")
    } else {
        format!("{left}{right}")
    }
}

fn tight(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::Pow | BinaryOp::Interact | BinaryOp::Range)
}

/// The level of an operator: those of one level are broken together.
fn rank(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Or => 1,
        BinaryOp::And => 2,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            3
        }
        BinaryOp::Range => 4,
        BinaryOp::Add | BinaryOp::Sub => 5,
        BinaryOp::Mul | BinaryOp::Div => 7,
        BinaryOp::Interact => 8,
        BinaryOp::Pow => 9,
    }
}
