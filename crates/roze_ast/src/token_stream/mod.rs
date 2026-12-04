use roze_lexer::{CommentKind as RawCommentKind, Lexer, Token as RawToken, TokenKind as RawKind};
use roze_span::{Symbol, kw};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.start, self.end)
    }
}

impl std::ops::Index<Span> for str {
    type Output = str;

    fn index(&self, index: Span) -> &Self::Output {
        &self[index.start as usize..index.end as usize]
    }
}

impl Span {
    pub const fn new(start: u32, end: u32) -> Self {
        Span { start, end }
    }

    pub const fn dummy() -> Self {
        Self::new(u32::MAX, u32::MAX)
    }
}

/// Converts a [`RawToken`] into a Span
const fn span(token: &RawToken) -> Span {
    Span::new(token.start, token.end)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenBinOp {
    Asterisk,
    Slash,
    Plus,
    Minus,
    Percent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lit {
    Bool(bool),
    Str(Symbol),
    Num(Symbol),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Delimiter {
    Paren,
    Bracket,
    Brace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Eof,
    Invalid,
    Semi,
    Comma,
    Exclamation,
    Dot,
    DotDot,
    DotDotEq,
    Colon,
    ColonColon,
    Arrow,
    Eq,
    EqEq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AmperAmper,
    PipePipe,
    BinOp(TokenBinOp),
    Compound(TokenBinOp),
    DelimStart(Delimiter),
    DelimEnd(Delimiter),
    Ident(Symbol),
    Underscore,
    As,
    Fn,
    In,
    If,
    Let,
    Mut,
    Use,
    Mod,
    Pub,
    For,
    Else,
    Loop,
    Const,
    Break,
    While,
    Return,
    Static,
    Continue,
    Literal(Lit),
    Lifetime(Symbol),
}

impl TokenKind {
    pub const LITERAL_TRUE: TokenKind = TokenKind::Literal(Lit::Bool(true));
    pub const LITERAL_FALSE: TokenKind = TokenKind::Literal(Lit::Bool(false));
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

// notify about any changes to the keywords.
// if the keyword count changes, it's prudent to also modify this file.
const _: () = assert!(kw::COUNT == 19);
const _: () = assert!(std::mem::size_of::<Token>() <= 16);

fn try_sym_as_kw(sym: Symbol) -> TokenKind {
    match sym.id() {
        kw::AS => TokenKind::As,
        kw::FN => TokenKind::Fn,
        kw::IN => TokenKind::In,
        kw::IF => TokenKind::If,
        kw::LET => TokenKind::Let,
        kw::MUT => TokenKind::Mut,
        kw::USE => TokenKind::Use,
        kw::MOD => TokenKind::Mod,
        kw::PUB => TokenKind::Pub,
        kw::FOR => TokenKind::For,
        kw::LOOP => TokenKind::Loop,
        kw::TRUE => TokenKind::LITERAL_TRUE,
        kw::FALSE => TokenKind::LITERAL_FALSE,
        kw::CONST => TokenKind::Const,
        kw::BREAK => TokenKind::Break,
        kw::WHILE => TokenKind::While,
        kw::RETURN => TokenKind::Return,
        kw::STATIC => TokenKind::Static,
        kw::CONTINUE => TokenKind::Continue,
        _ => TokenKind::Ident(sym),
    }
}

fn intern_raw_token(s: &str, t: &RawToken) -> Symbol {
    Symbol::intern(&s[t.start as usize..t.end as usize])
}

pub fn bake(s: &str /* error emitter struct here */) -> Vec<Token> {
    let mut lexer = Lexer::new(s);

    let mut cooked: Vec<Token> = vec![];

    let mut is_eof = false;
    while !is_eof {
        let token = lexer.next_token();

        let cooked_kind = match token.kind {
            RawKind::Comment(_) | RawKind::NewLine => {
                // For now, ignore the comments and new lines.
                // Those tokens are important for the Trivia and not general parsing.
                continue;
            }
            RawKind::Str { closed } => {
                /* check the Str token and return new */
                if !closed {
                    panic!("{} Unclosed string", span(&token));
                }

                let data_span = Span::new(token.start + 1, token.end - 1);
                let sym = Symbol::intern(&s[data_span]);
                TokenKind::Literal(Lit::Str(sym))
            }
            RawKind::Underscore => TokenKind::Underscore,
            RawKind::SymbolName => {
                let sym = intern_raw_token(s, &token);
                try_sym_as_kw(sym)
            }
            RawKind::Lifetime { invalid } => {
                /* check if lifetime is invalid and report the error */
                if invalid {
                    panic!("{} invalid lifetime, try `'<identifier>`", span(&token))
                }
                let sym = intern_raw_token(s, &token);
                TokenKind::Lifetime(sym)
            }
            RawKind::Eof => {
                is_eof = true;
                TokenKind::Eof
            }
            RawKind::Num => {
                let sym = intern_raw_token(s, &token);
                TokenKind::Literal(Lit::Num(sym))
            }
            RawKind::Semi => TokenKind::Semi,
            RawKind::Comma => TokenKind::Comma,
            RawKind::Invalid => TokenKind::Invalid,
            RawKind::Exclamation => TokenKind::Exclamation,
            RawKind::Dot => TokenKind::Dot,
            RawKind::DotDot => TokenKind::DotDot,
            RawKind::DotDotEq => TokenKind::DotDotEq,
            RawKind::Colon => TokenKind::Colon,
            RawKind::ColonColon => TokenKind::ColonColon,
            RawKind::Arrow => TokenKind::Arrow,
            RawKind::Eq => TokenKind::Eq,
            RawKind::EqEq => TokenKind::EqEq,
            RawKind::NotEq => TokenKind::NotEq,
            RawKind::Lt => TokenKind::Lt,
            RawKind::LtEq => TokenKind::LtEq,
            RawKind::Gt => TokenKind::Gt,
            RawKind::GtEq => TokenKind::GtEq,
            RawKind::AmperAmper => TokenKind::AmperAmper,
            RawKind::PipePipe => TokenKind::PipePipe,
            RawKind::Asterisk => TokenKind::BinOp(TokenBinOp::Asterisk),
            RawKind::Slash => TokenKind::BinOp(TokenBinOp::Slash),
            RawKind::Plus => TokenKind::BinOp(TokenBinOp::Plus),
            RawKind::Minus => TokenKind::BinOp(TokenBinOp::Minus),
            RawKind::Percent => TokenKind::BinOp(TokenBinOp::Percent),
            RawKind::AsteriskEq => TokenKind::Compound(TokenBinOp::Asterisk),
            RawKind::SlashEq => TokenKind::Compound(TokenBinOp::Slash),
            RawKind::PlusEq => TokenKind::Compound(TokenBinOp::Plus),
            RawKind::MinusEq => TokenKind::Compound(TokenBinOp::Minus),
            RawKind::PercentEq => TokenKind::Compound(TokenBinOp::Percent),
            RawKind::LParen => TokenKind::DelimStart(Delimiter::Paren),
            RawKind::LBracket => TokenKind::DelimStart(Delimiter::Bracket),
            RawKind::LCurly => TokenKind::DelimStart(Delimiter::Brace),
            RawKind::RParen => TokenKind::DelimEnd(Delimiter::Paren),
            RawKind::RBracket => TokenKind::DelimEnd(Delimiter::Bracket),
            RawKind::RCurly => TokenKind::DelimEnd(Delimiter::Brace),
        };

        let token = Token {
            kind: cooked_kind,
            span: span(&token),
        };

        cooked.push(token);
    }

    cooked
}

pub struct TokenStream {
    tokens: Vec<Token>,
    index: usize,
}

impl TokenStream {
    /// NOTE: This function might need to accept and pass `diag` later to `bake`
    pub fn new(s: &str) -> Self {
        let tokens = bake(s);
        Self { tokens, index: 0 }
    }

    /// Returns the [`Token`] behind the `n` index, if one is invalid, returns the `eof`
    pub fn get_or_eof(&self, n: usize) -> Token {
        self.tokens.get(n).unwrap_or(&self.get_eof()).clone()
    }

    /// Returns `index` of the Stream
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the amount of tokens including the `eof`
    pub fn count(&self) -> usize {
        self.tokens.len() - 1
    }

    /// Returns the `eof` from tokens
    pub fn get_eof(&self) -> Token {
        self.tokens.last().unwrap().clone()
    }

    /// Returns the [`Token`] behind the current `index`
    pub fn cur(&self) -> Token {
        self.tokens[self.index].clone()
    }

    /// Returns the previous [`Token`] from the Stream
    pub fn prev(&self) -> Token {
        self.tokens[self.index - 1].clone()
    }

    /// Returns the nth [`Token`] in the Stream.
    /// Index 0 corresponds to the current token
    pub fn n(&self, n: usize) -> Token {
        self.get_or_eof(self.index.saturating_add(n))
    }

    /// Bumps the Stream by 1
    pub fn advance(&mut self) {
        self.index = self.index.saturating_add(1).min(self.count())
    }

    /// Skips `n` amount of tokens in the Stream
    pub fn skip(&mut self, n: usize) {
        self.index = self.index.saturating_add(n).min(self.count());
    }

    /// Bumps the Stream and returns the [`Token`] that had been bumped
    pub fn bump(&mut self) -> Token {
        let token = self.cur();
        self.advance();
        token
    }
}

#[cfg(test)]
mod tests {
    use crate::token_stream::{Span, Token, TokenKind, TokenStream};

    #[test]
    fn token_stream_peek_and_advance() {
        let mut s = TokenStream::new("&& || ..");
        let amper_amper = Token {
            kind: TokenKind::AmperAmper,
            span: Span::new(0, 2),
        };
        let pipe_pipe = Token {
            kind: TokenKind::PipePipe,
            span: Span::new(3, 5),
        };
        let dot_dot = Token {
            kind: TokenKind::DotDot,
            span: Span::new(6, 8),
        };
        let eof = Token {
            kind: TokenKind::Eof,
            span: Span::new(8, 8),
        };

        assert_eq!(3, s.count());

        assert_eq!(0, s.index());
        assert_eq!(amper_amper.clone(), s.cur());
        assert_eq!(amper_amper.clone(), s.n(0));
        assert_eq!(pipe_pipe.clone(), s.n(1));
        assert_eq!(eof.clone(), s.n(3));
        assert_eq!(eof.clone(), s.get_eof());
        assert_eq!(pipe_pipe.clone(), s.get_or_eof(1));
        assert_eq!(eof.clone(), s.get_or_eof(6));

        assert_eq!(amper_amper.clone(), s.bump());
        assert_eq!(1, s.index());
        assert_eq!(amper_amper.clone(), s.prev());
        assert_eq!(pipe_pipe.clone(), s.cur());
        assert_eq!(dot_dot.clone(), s.n(1));

        s.skip(1);
        assert_eq!(dot_dot.clone(), s.cur());
        s.skip(10);
        assert_eq!(3, s.index());
    }

    #[test]
    #[should_panic]
    fn token_stream_panic_when_calling_prev_on_no_bumped() {
        let s = TokenStream::new("");
        let eof = Token {
            kind: TokenKind::Eof,
            span: Span::dummy(),
        };
        assert_eq!(eof, s.prev());
    }
}
