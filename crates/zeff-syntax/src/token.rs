//! Tokens (Language Reference, section 3.4, "Tokens").

use zeff_diagnostics::Span;

/// The 29 reserved words of section 3.1: the 18 in use and the 11 reserved for later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    Let,
    Fn,
    If,
    Else,
    Case,
    For,
    In,
    Break,
    Continue,
    Return,
    Use,
    Model,
    Dag,
    As,
    True,
    False,
    Na,
    Inf,
    // Reserved for later use, so that no edition is needed to add them.
    Type,
    While,
    Match,
    Mut,
    Pub,
    Loop,
    Trait,
    Impl,
    // Reserved at release 0.11.0, before the names freeze (open decisions #84 and #119).
    Each,
    Diagram,
    // Reserved at release 0.12.0 for the block that prepares data for a model (open
    // decision #353).
    Features,
}

impl Keyword {
    /// All 29, the 18 in use first.
    pub const ALL: [Keyword; 29] = [
        Keyword::Let,
        Keyword::Fn,
        Keyword::If,
        Keyword::Else,
        Keyword::Case,
        Keyword::For,
        Keyword::In,
        Keyword::Break,
        Keyword::Continue,
        Keyword::Return,
        Keyword::Use,
        Keyword::Model,
        Keyword::Dag,
        Keyword::As,
        Keyword::True,
        Keyword::False,
        Keyword::Na,
        Keyword::Inf,
        Keyword::Type,
        Keyword::While,
        Keyword::Match,
        Keyword::Mut,
        Keyword::Pub,
        Keyword::Loop,
        Keyword::Trait,
        Keyword::Impl,
        Keyword::Each,
        Keyword::Diagram,
        Keyword::Features,
    ];

    /// The word as written (`NA` and `Inf` keep their capitals).
    pub fn as_str(self) -> &'static str {
        match self {
            Keyword::Let => "let",
            Keyword::Fn => "fn",
            Keyword::If => "if",
            Keyword::Else => "else",
            Keyword::Case => "case",
            Keyword::For => "for",
            Keyword::In => "in",
            Keyword::Break => "break",
            Keyword::Continue => "continue",
            Keyword::Return => "return",
            Keyword::Use => "use",
            Keyword::Model => "model",
            Keyword::Dag => "dag",
            Keyword::As => "as",
            Keyword::True => "true",
            Keyword::False => "false",
            Keyword::Na => "NA",
            Keyword::Inf => "Inf",
            Keyword::Type => "type",
            Keyword::While => "while",
            Keyword::Match => "match",
            Keyword::Mut => "mut",
            Keyword::Pub => "pub",
            Keyword::Loop => "loop",
            Keyword::Trait => "trait",
            Keyword::Impl => "impl",
            Keyword::Each => "each",
            Keyword::Diagram => "diagram",
            Keyword::Features => "features",
        }
    }

    /// The keyword a word spells, if any. Case matters: `Let` and `na` are ordinary names.
    pub fn from_word(word: &str) -> Option<Keyword> {
        Keyword::ALL.into_iter().find(|k| k.as_str() == word)
    }

    /// One of the eleven reserved so that a later release can give them a meaning.
    pub fn is_reserved_for_later(self) -> bool {
        self.written_today().is_some()
    }

    /// For a word reserved for later use, what a script writes today in its place (open
    /// decision #342): the first part of the help line of the message that refuses the word.
    /// The words in use have none.
    pub fn written_today(self) -> Option<&'static str> {
        Some(match self {
            Keyword::Type => {
                "Zeff has no named types yet. A record, as in `{x: 1.0, y: 2.0}`, keeps named values together"
            }
            Keyword::While => {
                "Zeff has no `while`. Loops are `for` over a known length, and `iterate` repeats until convergence"
            }
            Keyword::Loop => {
                "Zeff has no `loop`. Loops are `for` over a known length, and `iterate` repeats until convergence"
            }
            Keyword::Match => {
                "Zeff has no `match`. `case` chooses among conditions, as in `case { x > 0 => \"up\", _ => \"down\" }`"
            }
            Keyword::Mut => {
                "a binding never changes. `let` binds the new value, to a new name or to the same one again"
            }
            Keyword::Pub => {
                "Zeff has no `pub`. Other files can use every function of a file in `functions/`, except one whose name begins with `_`"
            }
            Keyword::Trait => {
                "Zeff has no `trait` yet. A function written with `fn` names the type of each argument it takes"
            }
            Keyword::Impl => {
                "Zeff has no `impl` yet. A function written with `fn` is called on its first argument, as in `x.twice()`"
            }
            Keyword::Each => {
                "`each`, for a call made once for each of several variables, comes in a later release. Today a `for` makes the calls, as in `[for v in vars(a, b) { data.t_test(v) }]`"
            }
            Keyword::Diagram => {
                "the `diagram { }` block comes in a later release. Today `dag { }` writes a causal graph, and `.plot()` draws it"
            }
            Keyword::Features => {
                "the `features { }` block, which prepares data for a model, comes in a later release. Today a preparation is written on the frame, as in `data.add(z = standardize(x))`"
            }
            _ => return None,
        })
    }

    /// The help line of the message that refuses a word reserved for later use: what to write
    /// today, then how a variable of that name is written.
    pub fn help_when_refused(self) -> Option<String> {
        let today = self.written_today()?;
        Some(format!(
            "{today}. A variable called `{word}` is written in backticks, as `` `{word}` ``",
            word = self.as_str()
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// A name: ASCII letters, digits and `_`, or any text in backticks (the backticks are not part
    /// of the value). A reserved word in backticks is a name.
    Name(String),
    Keyword(Keyword),
    /// `_` alone, the catch-all of `case`.
    Underscore,
    /// An integer literal. The value is the magnitude as written: it may be 2^63, which is allowed
    /// only directly after a minus sign (section 3.2); the parser checks that.
    Int(u64),
    Float(f64),
    /// A string with its escapes decoded.
    Str(String),
    /// A raw string, `r"..."`, without escapes.
    RawStr(String),
    /// A `///` line: the text after the slashes, without one leading space.
    Doc(String),

    LParen,
    RParen,
    LBracket,
    RBracket,
    /// `{` of a record literal or a record type.
    LBrace,
    /// `{` that opens a body: a block, the arms of a `case`, a `model { }` or a `dag { }`. The
    /// lexer tells the two apart because a line break means something different inside them.
    LBlock,
    /// `}` of either kind.
    RBrace,
    Comma,
    /// `.`
    Dot,
    /// `..`: range and spread.
    DotDot,
    Colon,
    /// `::`
    ColonColon,
    /// `:=`
    ColonEq,
    /// `=`
    Assign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    /// `=>`
    FatArrow,
    /// `->`
    Arrow,
    /// `<->`
    BiArrow,
    /// `--`, only inside a `dag { }` block; elsewhere two minus signs.
    DashDash,
    /// `~`
    Tilde,
    /// `=~`
    EqTilde,
    /// `~~`
    TildeTilde,
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Bang,
    AndAnd,
    OrOr,
    /// A single `|`, which appears only between the words of a type (`classical | robust`); the
    /// parser refuses it anywhere else (Z0315).
    Pipe,
    /// `?`, after a type.
    Question,

    /// A line break that ends a statement or a line of a `model { }` or `dag { }` block.
    Newline,
    /// The end of the text.
    Eof,
    /// Something the lexer could not read. The lexer has already reported it; later stages skip it
    /// without a second message.
    Error,
}

impl TokenKind {
    /// Whether a line ending with this token carries on to the next line (section 3.1: a comma, a
    /// binary operator, `=`, `=>`, `->`, `::`).
    pub fn continues_line(&self) -> bool {
        matches!(
            self,
            TokenKind::Comma
                | TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::Star
                | TokenKind::Slash
                | TokenKind::Caret
                | TokenKind::EqEq
                | TokenKind::NotEq
                | TokenKind::Lt
                | TokenKind::Le
                | TokenKind::Gt
                | TokenKind::Ge
                | TokenKind::AndAnd
                | TokenKind::OrOr
                | TokenKind::Tilde
                | TokenKind::EqTilde
                | TokenKind::TildeTilde
                | TokenKind::Colon
                | TokenKind::ColonEq
                | TokenKind::ColonColon
                | TokenKind::DotDot
                | TokenKind::Assign
                | TokenKind::FatArrow
                | TokenKind::Arrow
                | TokenKind::BiArrow
                | TokenKind::DashDash
                | TokenKind::Keyword(Keyword::As)
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}
