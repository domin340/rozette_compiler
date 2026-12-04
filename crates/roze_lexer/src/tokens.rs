#[derive(displaydoc::Display, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommentKind {
    /// <file_comment>
    File,
    /// <doc_comment>
    Doc,
    /// <line_comment>
    Line,
    /// <inline_comment>
    Inline { closed: bool },
}

#[derive(displaydoc::Display, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// <eof>
    Eof,
    /// <invalid>
    Invalid,
    /// `;`
    Semi,
    /// `,`
    Comma,
    /// `!`
    Exclamation,
    /// `.`
    Dot,
    /// `..`
    DotDot,
    /// `..=`
    DotDotEq,
    /// `:`
    Colon,
    /// `::`
    ColonColon,
    /// `->`
    Arrow,
    /// `=`
    Eq,
    /// `==`
    EqEq,
    /// `!=`
    NotEq,
    /// `<`
    Lt,
    /// `<=`
    LtEq,
    /// `>`
    Gt,
    /// `>=`
    GtEq,
    /// `&&`
    AmperAmper,
    /// `||`
    PipePipe,
    /// `*`
    Asterisk,
    /// `/`
    Slash,
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `%`
    Percent,
    /// `*=`
    AsteriskEq,
    /// `/=`
    SlashEq,
    /// `+=`
    PlusEq,
    /// `-=`
    MinusEq,
    /// `%=`
    PercentEq,
    /// `_`
    Underscore,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `{{`
    LCurly,
    /// `}}`
    RCurly,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// <symbol>
    SymbolName,
    /// <num>
    Num,
    /// <str>
    Str { closed: bool },
    /// <lifetime>
    Lifetime { invalid: bool },
    /// `true`
    True,
    /// `false`
    False,
    /// `\n`
    NewLine,
    /// `{0}`
    Comment(CommentKind),
}

/// Token {{ kind: {kind}, start: {start}, end: {end} }}
#[derive(displaydoc::Display, Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: u32,
    pub end: u32,
}

impl Token {
    pub const DUMMY: Token = Token {
        kind: TokenKind::Invalid,
        start: u32::MAX,
        end: u32::MAX,
    };
}

pub fn is_ident_start(c: char) -> bool {
    unicode_ident::is_xid_start(c) || c == '_'
}

pub fn is_ident_continue(c: char) -> bool {
    unicode_ident::is_xid_continue(c) || c == '_'
}
