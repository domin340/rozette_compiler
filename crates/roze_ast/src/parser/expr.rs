use crate::{
    BinOp, CompoundOp, Expr, ExprKind, Lit, UnaryOp,
    ast_decl::{ForLoop, Ident, Label, RangeKind},
    parser::Parser,
};
use TokenKind::*;
use roze_lexer::TokenKind;
use roze_span::{Span, Symbol};
use thin_vec::ThinVec;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prec {
    Grouping,
    Unary,
    Cast,
    Product,
    Sum,
    Comp,
    Eq,
    Logical,
    Assignment,
    #[default]
    Lowest,
}

impl Prec {
    pub fn token(token: TokenKind) -> Option<Self> {
        Some(match token {
            Asterisk | Slash | Percent => Self::Product,
            Plus | Minus => Self::Sum,
            As => Self::Cast,
            Lt | Gt | LtEq | GtEq => Self::Comp,
            EqEq | NotEq => Self::Eq,
            Eq | AsteriskEq | SlashEq | PercentEq | PlusEq | MinusEq => Self::Assignment,
            AmperAmper | PipePipe => Self::Logical,
            LParen | Dot | DotDot | DotDotEq => Self::Grouping,
            _ => return None,
        })
    }
}

impl Parser<'_> {
    fn parse_tupled_exprs(&mut self) -> ThinVec<Box<Expr>> {
        debug_assert_eq!(self.prev.kind, LParen);
        self.parse_terminated(Comma, RParen, Self::parse_expr)
    }

    /// Parses an expression that only be followed after a label.
    fn parse_labeled_expr(&mut self, label: Option<Label>) -> ExprKind {
        self.advance();
        match self.prev.kind {
            For => self.eat_for_expr(label),
            While => self.eat_while_expr(label),
            Loop => self.eat_loop_expr(label),
            LCurly => ExprKind::Block(label, self.parse_stmt_block().into()),
            k => panic!("Expected a loop expression. Found token: {k}"),
        }
    }

    pub(crate) fn parse_lhs_atomic(&mut self) -> Box<Expr> {
        let token = self.token();
        let kind = match token.kind {
            unary @ (Minus | Exclamation) => {
                self.advance();
                let op = match unary {
                    Minus => UnaryOp::Minus,
                    Exclamation => UnaryOp::BitNot,
                    _ => unreachable!("`unary` doesn't guard all cases"),
                };

                let rhs = self.parse_expr_in_prec(Prec::Unary).into();
                ExprKind::Unary(op, rhs)
            }
            Str { closed } => {
                if !closed {
                    panic!("<str> isn't closed. Terminate the string with `\"`");
                }

                ExprKind::Lit(self.parse_str_lit())
            }
            If => {
                self.advance();
                let cond = self.parse_expr();
                let blk = self.parse_stmt_block();

                let else_expr = if self.check(Else) {
                    Some(self.parse_expr())
                } else {
                    None
                };

                ExprKind::If(cond, blk.into(), else_expr)
            }
            // rn, assume it's a block
            LCurly => ExprKind::Block(None, self.parse_stmt_block().into()),
            Lifetime { invalid: _ } => {
                let label = self.try_parse_label();
                self.expect(Colon);
                self.parse_labeled_expr(label)
            }
            For => {
                self.advance();
                self.eat_for_expr(None)
            }
            While => {
                self.advance();
                self.eat_while_expr(None)
            }
            Loop => {
                self.advance();
                self.eat_loop_expr(None)
            }
            // (RangeTo and RangeToInclusive) range expressions
            //  ^^ HalfOpen ^^ Closed
            // this block also parses RangeFull.
            k @ (DotDot | DotDotEq) => {
                self.advance();

                let range_kind = if k == DotDot {
                    RangeKind::HalfOpen
                } else {
                    RangeKind::Closed
                };

                ExprKind::Range(None, self.try_parse_expr(), range_kind)
            }
            LParen => {
                self.advance();
                let exprs = self.parse_tupled_exprs();
                match exprs.len() {
                    // `()`
                    //  ^^ no elements inside the tuple, just a unit
                    0 => ExprKind::Unit,
                    // unwrap only the first element of the tupled expressions
                    1 => ExprKind::Paren(exprs.into_iter().next().unwrap()),
                    _ => ExprKind::Tup(exprs),
                }
            }
            Num => ExprKind::Lit(self.parse_num_lit()),
            val @ (True | False) => {
                self.advance();
                let bool = Lit::Bool(val == True);
                ExprKind::Lit(bool)
            }
            ColonColon | Ident => ExprKind::Path(self.parse_path()),
            k => {
                self.advance();
                panic!("unsupported token {k} while parsing lhs expression");
            }
        };

        let span = self.record_span(token.start);
        Box::new(Expr { kind, span })
    }

    pub(crate) fn can_begin_expr(&self) -> bool {
        match self.token().kind {
            Ident | ColonColon | // ident, path start
            LParen | LBracket | LCurly | Lt | // group
            Return | Break | Continue |
            DotDot | DotDotEq |
            Lifetime { invalid: _ } | // lifetime
            For | While | Loop | If |
            True | False | Str { closed: _ } | Num | // literals
            Exclamation | Minus => true, // unary
            _ => false,
        }
    }

    fn eat_while_expr(&mut self, label: Option<Label>) -> ExprKind {
        debug_assert_eq!(self.prev.kind, While);
        let cond = self.parse_expr();
        let blk = self.parse_stmt_block();
        ExprKind::While(label, cond.into(), blk.into())
    }

    fn eat_loop_expr(&mut self, label: Option<Label>) -> ExprKind {
        debug_assert_eq!(self.prev.kind, Loop);
        let blk = self.parse_stmt_block();
        ExprKind::Loop(label, blk.into())
    }

    fn eat_for_expr(&mut self, label: Option<Label>) -> ExprKind {
        debug_assert_eq!(self.prev.kind, For);
        let pat = self.parse_pat();
        self.expect(In);
        let iter = self.parse_expr();
        let blk = self.parse_stmt_block();

        let for_loop = ForLoop {
            label,
            pat,
            iter,
            blk,
        };

        ExprKind::For(Box::new(for_loop))
    }

    pub(crate) fn parse_expr_in_prec(&mut self, min_prec: Prec) -> Box<Expr> {
        let start_token = self.token();

        let mut lhs = match start_token.kind {
            Return => {
                self.advance();
                return Box::new(Expr {
                    kind: ExprKind::Ret(self.try_parse_expr()),
                    span: self.record_span(start_token.start),
                });
            }
            Break => {
                self.advance();
                return Box::new(Expr {
                    kind: ExprKind::Break(self.try_parse_label(), self.try_parse_expr()),
                    span: self.record_span(start_token.start),
                });
            }
            Continue => {
                self.advance();
                return Box::new(Expr {
                    kind: ExprKind::Continue(self.try_parse_label()),
                    span: self.record_span(start_token.start),
                });
            }
            _ => self.parse_lhs_atomic(),
        };

        while let token = self.token()
            && let Some(this_prec) = Prec::token(token.kind)
            && this_prec <= min_prec
        {
            self.advance(); // skipping the operator

            let kind = match token.kind {
                k @ (Plus | Minus | Asterisk | Slash | Percent | AmperAmper | PipePipe | Lt
                | LtEq | Gt | GtEq | EqEq | NotEq) => {
                    let bin_op = match k {
                        Plus => BinOp::Add,
                        Minus => BinOp::Sub,
                        Asterisk => BinOp::Mul,
                        Slash => BinOp::Div,
                        Percent => BinOp::Mod,
                        AmperAmper => BinOp::And,
                        PipePipe => BinOp::Or,
                        Lt => BinOp::Lt,
                        LtEq => BinOp::LtEq,
                        Gt => BinOp::Gt,
                        GtEq => BinOp::GtEq,
                        EqEq => BinOp::EqEq,
                        NotEq => BinOp::NotEq,
                        _ => unreachable!("`bin_op` doesn't goard all cases"),
                    };

                    let rhs = self.parse_expr_in_prec(this_prec);
                    ExprKind::Binary(lhs.into(), bin_op, rhs)
                }
                k @ (DotDot | DotDotEq) => {
                    let range_kind = match k {
                        DotDot => RangeKind::HalfOpen,
                        DotDotEq => RangeKind::Closed,
                        _ => unreachable!(),
                    };

                    let rhs = self.try_parse_expr();

                    // Nothing comes after `Range`, because of `try_parse_expr` above.
                    return Box::new(Expr {
                        kind: ExprKind::Range(Some(lhs), rhs, range_kind),
                        span: self.record_span(start_token.start),
                    });
                }
                k @ (PlusEq | MinusEq | AsteriskEq | SlashEq | PercentEq) => {
                    let compound_op = match k {
                        PlusEq => CompoundOp::Add,
                        MinusEq => CompoundOp::Sub,
                        AsteriskEq => CompoundOp::Mul,
                        SlashEq => CompoundOp::Div,
                        PercentEq => CompoundOp::Mod,
                        _ => unreachable!("`compound_op` doesn't guard all cases"),
                    };

                    let rhs = self.parse_expr_in_prec(this_prec);
                    ExprKind::Compound(lhs, compound_op, rhs)
                }
                As => ExprKind::Cast(lhs, self.parse_ty_pat()),
                LParen => {
                    let args = self.parse_tupled_exprs();
                    ExprKind::Call(lhs, args)
                }
                Eq => {
                    let rhs = self.parse_expr_in_prec(this_prec);
                    ExprKind::Assign(lhs, rhs)
                }
                k => panic!("unsupported token {k} while parsing expression"),
            };

            let span = self.record_span(start_token.start);
            lhs = Box::new(Expr { kind, span });
        }

        lhs
    }

    pub(crate) fn try_parse_expr(&mut self) -> Option<Box<Expr>> {
        if self.can_begin_expr() {
            Some(self.parse_expr().into())
        } else {
            None
        }
    }

    pub(crate) fn try_parse_label(&mut self) -> Option<Label> {
        let token = self.token();

        if let Lifetime { invalid } = token.kind {
            self.advance();

            if invalid {
                let s = &self.s[&token];
                panic!("Invalid lifetime syntax `{s}`, try: `'<ident>`",);
            }

            // take the identifier from lifetime
            // `'hello`
            //  ^      ^ possibly colon after lifetime
            //  | skip this single quote
            let span = Span::new(token.start + 1, token.end);
            let name = Symbol::intern(&self.s[span.clone()]);

            Some(Label(Ident { name, span }))
        } else {
            None
        }
    }

    pub(crate) fn parse_expr(&mut self) -> Box<Expr> {
        self.parse_expr_in_prec(Prec::Lowest)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Parser, humanize::Human, tree};
    use pretty_assertions::assert_str_eq;

    #[test]
    fn parse_loop() {
        let mut parser = Parser::new("'a: loop {}");
        assert_str_eq!(
            tree! {
                Loop {
                    a
                    Block {
                        (empty)
                    }
                }
            },
            parser.parse_expr().to_human_default()
        );
    }

    #[test]
    fn parse_cast_in_precedence() {
        let mut parser = Parser::new("10 + 2 as usize - 20");
        assert_str_eq!(
            tree! {
                Binary {
                    10
                    Add
                    Binary {
                        Cast {
                            2
                            Ty {
                                usize
                            }
                        }
                        Sub
                        20
                    }
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    fn parse_while_loop() {
        let mut parser = Parser::new("while expr && expr2 {}");
        assert_str_eq!(
            tree! {
                While {
                    Binary {
                        expr
                        And
                        expr2
                    }
                    Block {
                        (empty)
                    }
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_tup() {
        let mut parser = Parser::new("(1, 2,); (1); ()");
        assert_str_eq!(
            tree! {
                Tup {
                    1
                    2
                }
            },
            parser.parse_expr().to_human_default(),
        );
        parser.advance();
        assert_str_eq!(
            tree! {
                Paren {
                    1
                }
            },
            parser.parse_expr().to_human_default(),
        );
        parser.advance();
        assert_str_eq!(tree!(Unit), parser.parse_expr().to_human_default())
    }

    #[test]
    fn parse_if() {
        let mut parser = Parser::new("if true { 1 + 2 } else if 3 { 4 } else { 5 }");
        assert_str_eq!(
            tree! {
                If {
                    true
                    Block {
                        Expr {
                            Binary {
                                1
                                Add
                                2
                            }
                        }
                    }
                    If {
                        3
                        Block {
                            Expr {
                                4
                            }
                        }
                        Block {
                            Expr {
                                5
                            }
                        }
                    }
                }
            },
            parser.parse_expr().to_human_default()
        );
    }

    #[test]
    fn parse_ranges() {
        let mut parser = Parser::new("1..1 1..=1 1..; ..1; ..=1; ..");
        assert_str_eq!(
            tree! {
                Range {
                    1
                    HalfOpen
                    1
                }
            },
            parser.parse_expr().to_human_default(),
        );
        assert_str_eq!(
            tree! {
                Range {
                    1
                    Closed
                    1
                }
            },
            parser.parse_expr().to_human_default(),
        );
        assert_str_eq!(
            tree! {
                Range {
                    1
                    HalfOpen
                }
            },
            parser.parse_expr().to_human_default(),
        );
        parser.advance(); // Semi
        assert_str_eq!(
            tree! {
                Range {
                    HalfOpen
                    1
                }
            },
            parser.parse_expr().to_human_default(),
        );
        parser.advance(); // Semi
        assert_str_eq!(
            tree! {
                Range {
                    Closed
                    1
                }
            },
            parser.parse_expr().to_human_default(),
        );
        parser.advance();
        assert_str_eq!(
            tree! {
                Range {
                    HalfOpen
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_labeled_for_break_continue() {
        let mut parser = Parser::new("'label: for a in b {break 'label 10; continue 'label}");
        assert_str_eq!(
            tree! {
                For {
                    label
                    PatIdent {
                        a
                    }
                    b
                    Block {
                        Semi {
                            Break {
                                label
                                10
                            }
                        }
                        Expr {
                            Continue {
                                label
                            }
                        }
                    }
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_literals_and_ident() {
        let mut parser = Parser::new(r#""hello" 12.3e+2 0x3faFA true false identifier"#);
        assert_str_eq!(tree!("hello"), parser.parse_expr().to_human_default());
        assert_str_eq!(tree!(12.3e+2), parser.parse_expr().to_human_default());
        assert_str_eq!(tree!(0x3faFA), parser.parse_expr().to_human_default());
        assert_str_eq!(tree!(true), parser.parse_expr().to_human_default());
        assert_str_eq!(tree!(false), parser.parse_expr().to_human_default());
        assert_str_eq!(tree!(identifier), parser.parse_expr().to_human_default());
    }

    #[test]
    fn parse_call_expr_2() {
        let mut parser = Parser::new("true < false()");
        assert_str_eq!(
            tree! {
                Binary {
                    true
                    Lt
                    Call {
                        false
                    }
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_call_expr() {
        let mut parser = Parser::new("!x(2,) + 2");
        assert_str_eq!(
            tree! {
                Binary {
                    Unary {
                        BitNot
                        Call {
                            x
                            2
                        }
                    }
                    Add
                    2
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_return_expr() {
        let mut parser = Parser::new("return 10 return");
        assert_str_eq!(
            tree! {
                Ret {
                    10
                }
            },
            parser.parse_expr().to_human_default(),
        );
        assert_str_eq!(
            tree! {
                Ret
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_return_expr_str() {
        let mut parser = Parser::new("return return 10");
        assert_str_eq!(
            tree! {
                Ret {
                    Ret {
                        10
                    }
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_path_segs_glob() {
        let mut parser = Parser::new("::std");
        // At the moment, the only clue compiler has tto distinguish between
        // ""::std" and "std" is that the first is a thin vec of exactly one element.
        // However, `Humanizer` atm "doesn't care"
        assert_str_eq!(tree!(std), parser.parse_expr().to_human_default());

        // Original test that distinguishes the structure:

        // assert_eq!(
        //     Expr {
        //         kind: ExprKind::Path(Path::Segs(thin_vec![PathSeg {
        //             ident: Ident {
        //                 name: std,
        //                 span: Span::new(2, 5),
        //             },
        //             span: Span::new(0, 5)
        //         }])),
        //         span: Span::new(0, 5),
        //     },
        //     parser.parse_expr()
        // );
    }

    #[test]
    fn parse_path_segs() {
        let mut parser = Parser::new("hello::world::b");
        assert_str_eq!(
            tree!(hello::world::b),
            parser.parse_expr().to_human_default(),
        );
    }

    #[test]
    fn parse_binary_expressions() {
        let mut parser = Parser::new("10 + -10 * 2 + 2");
        assert_str_eq!(
            tree! {
                Binary {
                    10
                    Add
                    Binary {
                        Binary {
                            Unary {
                                Minus
                                10
                            }
                            Mul
                            2
                        }
                        Add
                        2
                    }
                }
            },
            parser.parse_expr().to_human_default(),
        );
    }
}
