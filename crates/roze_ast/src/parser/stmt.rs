use crate::{
    Pat, Stmt, StmtKind,
    ast_decl::{
        Block, Fn, Item, ItemKind, ItemsBlock, Local, LocalItem, LocalItemKind, Mod, Mutability,
        Param, Params, Path, PathSeg, UseTree, UseTreeSuf, Vis,
    },
    parser::{Parser, span},
};
use TokenKind::*;
use roze_lexer::TokenKind;
use roze_span::Span;
use thin_vec::{ThinVec, thin_vec};

impl Parser<'_> {
    pub(crate) fn parse_path(&mut self) -> Path {
        let (path, trailing_colon) = self.parse_path_lenient();

        if trailing_colon {
            let t = self.prev.kind;
            panic!("Expected <ident> or generic argument. Found {t}.");
        }

        path
    }

    /// `(leniently_parsed_path, trailing_colon_colon_token)`
    pub(crate) fn parse_path_lenient(&mut self) -> (Path, bool) {
        let start = self.token();
        if start.kind == Ident && self.stream.nth(1).kind != ColonColon {
            self.advance();
            return (Path::Simple(self.intern_ident(&start)), false);
        }

        let mut segs = thin_vec![];

        if start.kind == Ident {
            self.advance();
            segs.push(PathSeg {
                ident: self.intern_ident(&start),
                span: span(&start),
            });
        }

        let mut trailing_colon = false;

        while let token = self.token()
            && token.kind == ColonColon
        {
            self.advance(); // ColonColon

            if !self.check(Ident) {
                trailing_colon = true;
                break;
            }

            segs.push(PathSeg {
                ident: self.intern_ident(&self.prev),
                span: Span::new(token.start, self.prev.end),
            });
        }

        (Path::Segs(segs), trailing_colon)
    }

    fn parse_use_tree(&mut self) -> UseTree {
        let (pref, trailing_colon) = self.parse_path_lenient();

        let suf_token = self.token();
        let suf = match suf_token.kind {
            As => {
                self.advance();
                let ident = self.parse_ident();
                let span = Span::new(suf_token.start, self.prev.end);
                Some(UseTreeSuf::As(ident, span))
            }
            Asterisk if trailing_colon => {
                let start = self.prev.start; // ColonColon token
                self.advance();
                Some(UseTreeSuf::All(self.record_span(start)))
            }
            LCurly if trailing_colon => {
                let start = self.prev.start; // ColonColon token
                self.advance();
                let items = self.parse_terminated(Comma, RCurly, Self::parse_use_tree);
                Some(UseTreeSuf::Nested(items, self.record_span(start)))
            }
            k => {
                if trailing_colon {
                    panic!("Expected <ident> while parsing use tree. Found {k}");
                }

                None
            }
        };

        self.expect(Semi);

        UseTree { pref, suf }
    }

    fn parse_vis(&mut self) -> Vis {
        if self.check(Pub) {
            if self.check(LParen) {
                let start = self.prev.start;

                let shorthand = !self.check(In);
                let path = Box::new(self.parse_path());

                self.expect(RParen);

                Vis::Restricted {
                    path,
                    span: self.record_span(start),
                    shorthand,
                }
            } else {
                Vis::Pub
            }
        } else {
            Vis::Default
        }
    }

    fn parse_item(&mut self) -> Box<Item> {
        let start = self.token().start;
        let vis = self.parse_vis();

        let token = self.token();
        self.advance();

        let kind = match token.kind {
            Use => {
                let tree = self.parse_use_tree();
                self.expect(Semi);
                ItemKind::Use(tree.into())
            }
            kw @ (Static | Const) => {
                let kind = match kw {
                    Static => {
                        let mutability = Mutability(self.check(Mut));
                        LocalItemKind::Static(mutability)
                    }
                    Const => LocalItemKind::Const,
                    _ => unreachable!("`kw` doesn't guard case {kw}"),
                };

                let ident = self.parse_ident();
                self.expect(Colon);
                let ty = Box::new(self.parse_ty_pat());

                self.expect(Eq);
                let val = self.parse_expr();

                self.expect(Semi);
                ItemKind::Local(Box::new(LocalItem {
                    kind,
                    ident,
                    ty,
                    val,
                }))
            }
            Mod => {
                let ident = self.parse_ident();

                let blk = if self.check(LCurly) {
                    let start = self.prev.start;

                    let items = self.parse_brace_terminated(Self::parse_item);
                    let span = self.record_span(start);

                    Some(ItemsBlock { items, span })
                } else {
                    self.expect(Semi); // include mod is semi terminated
                    None
                };

                ItemKind::Mod(Box::new(Mod { ident, blk }))
            }
            Fn => {
                let ident = self.parse_ident();
                let params = Box::new(self.parse_fn_item_params());

                // `-> number`
                let ret_ty = if self.check(Arrow) {
                    Some(Box::new(self.parse_ty_pat()))
                } else {
                    None
                };

                // { <stmt>* }
                let blk = self.parse_stmt_block();

                ItemKind::Fn(Box::new(Fn {
                    ident,
                    params: params.into(),
                    ret_ty,
                    blk,
                }))
            }
            k => panic!("{k} is not a valid Item start."),
        };

        let span = self.record_span(start);
        Box::new(Item { vis, kind, span })
    }

    pub(crate) fn can_begin_item(&self) -> bool {
        match self.token().kind {
            Pub | Use | Fn | Const | Static | Mod => true,
            _ => false,
        }
    }

    pub(crate) fn parse_stmt(&mut self) -> Box<Stmt> {
        let token = self.token();

        let stmt_kind = match token.kind {
            _ if self.can_begin_item() => StmtKind::Item(self.parse_item().into()),
            Let => {
                self.advance(); // the keyword
                let pat: Box<Pat> = self.parse_pat().into();

                let ty = if self.check(Colon) {
                    Some(Box::new(self.parse_ty_pat()))
                } else {
                    None
                };

                let val = if self.check(Eq) {
                    Some(self.parse_expr())
                } else {
                    None
                };

                self.expect(Semi);
                StmtKind::Let(Box::new(Local { pat, ty, val }))
            }
            _ => {
                let expr = self.parse_expr().into();
                if self.check(Semi) {
                    StmtKind::Semi(expr)
                } else {
                    StmtKind::Expr(expr)
                }
            }
        };

        Box::new(Stmt {
            kind: stmt_kind,
            span: self.record_span(token.start),
        })
    }

    fn parse_fn_item_params(&mut self) -> Params {
        let token_start = self.token().start;

        self.expect(LParen);

        // `x: number, y: number)`
        //                       ^ optionally a comma can appear making it trailing
        let items = self.parse_terminated(Comma, RParen, Self::parse_fn_param);

        Params {
            items,
            span: self.record_span(token_start),
        }
    }

    pub(crate) fn parse_fn_param(&mut self) -> Param {
        let pat = self.parse_pat().into();

        let ty = if self.check(Colon) {
            Some(Box::new(self.parse_ty_pat()))
        } else {
            None
        };

        Param { pat, ty }
    }

    pub(crate) fn parse_stmt_block(&mut self) -> Block {
        self.expect(LCurly);
        let start = self.prev.start;
        let stmts = self.parse_brace_terminated(Self::parse_stmt);
        let span = self.record_span(start);
        Block { stmts, span }
    }

    fn parse_brace_terminated<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> ThinVec<T> {
        let mut items = ThinVec::new();
        while !matches!(self.token().kind, Eof | RCurly) {
            items.push(f(self));
        }

        self.expect(RCurly);
        items
    }
}

#[cfg(test)]
mod tests {
    use roze_span::{Span, Symbol};
    use thin_vec::thin_vec;

    use crate::{
        Expr, ExprKind, Lit, Parser, Pat, PatKind, Stmt, StmtKind,
        ast_decl::{
            Block, Fn, Ident, Item, ItemKind, ItemsBlock, Local, Mod, Mutability, Params, Path,
            PathSeg, TyPat, TyPatKind, Vis,
        },
        intern_all,
    };

    #[test]
    fn parse_mod_include() {
        let a_sym = intern_all!("a");
        let mut parser = Parser::new("mod a;");

        assert_eq!(
            Box::new(Item {
                vis: Vis::Default,
                kind: ItemKind::Mod(Box::new(Mod {
                    ident: Ident {
                        name: a_sym,
                        span: Span::new(4, 5),
                    },
                    blk: None,
                })),
                span: Span::new(0, 6),
            }),
            parser.parse_item(),
        );
    }

    #[test]
    fn parse_mod_block() {
        let (crate_sym, hello_sym) = intern_all!("crate", "hello");
        let mut parser = Parser::new("pub(in crate) mod hello {}");

        assert_eq!(
            Box::new(Item {
                vis: Vis::Restricted {
                    path: Box::new(Path::Simple(Ident {
                        name: crate_sym,
                        span: Span::new(7, 12),
                    })),
                    span: Span::new(3, 13),
                    shorthand: false
                },
                kind: ItemKind::Mod(Box::new(Mod {
                    ident: Ident {
                        name: hello_sym,
                        span: Span::new(18, 23),
                    },
                    blk: Some(ItemsBlock {
                        items: thin_vec![],
                        span: Span::new(24, 26),
                    }),
                })),
                span: Span::new(0, 26),
            }),
            parser.parse_item(),
        );
    }

    #[test]
    fn semi_and_semiless_expr() {
        let ten_sym = Symbol::intern("10");
        let mut parser = Parser::new("10; 10");

        assert_eq!(
            Box::new(Stmt {
                kind: StmtKind::Semi(Box::new(Expr {
                    kind: ExprKind::Lit(Lit::Num(ten_sym)),
                    span: Span::new(0, 2),
                })),
                span: Span::new(0, 3),
            }),
            parser.parse_stmt(),
        );

        assert_eq!(
            Box::new(Stmt {
                kind: StmtKind::Expr(Box::new(Expr {
                    kind: ExprKind::Lit(Lit::Num(ten_sym)),
                    span: Span::new(4, 6),
                })),
                span: Span::new(4, 6),
            }),
            parser.parse_stmt(),
        );
    }

    #[test]
    fn let_stmt_wildcard() {
        let ten_sym = Symbol::intern("10");
        let mut parser = Parser::new("let _ = 10;");

        assert_eq!(
            Box::new(Stmt {
                kind: StmtKind::Let(Box::new(Local {
                    pat: Box::new(Pat {
                        kind: PatKind::Discard,
                        span: Span::new(4, 5),
                    }),
                    val: Some(Box::new(Expr {
                        kind: ExprKind::Lit(Lit::Num(ten_sym)),
                        span: Span::new(8, 10),
                    })),
                    ty: None,
                })),
                span: Span::new(0, 11)
            }),
            parser.parse_stmt()
        );
    }

    #[test]
    fn let_stmt_mut_empty() {
        let a_sym = Symbol::intern("a");
        let mut parser = Parser::new("let mut a;");

        assert_eq!(
            Box::new(Stmt {
                kind: StmtKind::Let(Box::new(Local {
                    pat: Box::new(Pat {
                        kind: PatKind::Ident(
                            Mutability(true),
                            Ident {
                                name: a_sym,
                                span: Span::new(8, 9),
                            }
                        ),
                        span: Span::new(4, 9),
                    }),
                    val: None,
                    ty: None,
                })),
                span: Span::new(0, 10)
            }),
            parser.parse_stmt()
        );
    }

    #[test]
    fn fn_item_arrow_return() {
        let (name_sym, a_sym, ten_sym) = intern_all!("name", "a", "10");
        let mut parser = Parser::new("fn name() -> () { let a = 10; a 10 }");

        let blk = Block {
            stmts: thin_vec![
                Box::new(Stmt {
                    kind: StmtKind::Let(Box::new(Local {
                        pat: Box::new(Pat {
                            kind: PatKind::Ident(
                                Mutability(false),
                                Ident {
                                    name: a_sym,
                                    span: Span::new(22, 23),
                                }
                            ),
                            span: Span::new(22, 23),
                        }),
                        ty: None,
                        val: Some(Box::new(Expr {
                            kind: ExprKind::Lit(Lit::Num(ten_sym)),
                            span: Span::new(26, 28),
                        })),
                    })),
                    span: Span::new(18, 29),
                }),
                Box::new(Stmt {
                    kind: StmtKind::Expr(Box::new(Expr {
                        kind: ExprKind::Path(
                            Ident {
                                name: a_sym,
                                span: Span::new(30, 31),
                            }
                            .into()
                        ),
                        span: Span::new(30, 31),
                    })),
                    span: Span::new(30, 31),
                }),
                Box::new(Stmt {
                    kind: StmtKind::Expr(Box::new(Expr {
                        kind: ExprKind::Lit(Lit::Num(ten_sym)),
                        span: Span::new(32, 34),
                    })),
                    span: Span::new(32, 34),
                })
            ],
            span: Span::new(16, 36),
        };

        assert_eq!(
            Box::new(Stmt {
                kind: StmtKind::Item(Box::new(Item {
                    vis: Vis::Default,
                    kind: ItemKind::Fn(Box::new(Fn {
                        ident: Ident {
                            name: name_sym,
                            span: Span::new(3, 7)
                        },
                        params: Box::new(Params {
                            items: thin_vec![],
                            span: Span::new(7, 9),
                        }),
                        blk,
                        ret_ty: Some(Box::new(TyPat {
                            kind: TyPatKind::Unit,
                            span: Span::new(13, 15),
                        }))
                    })),
                    span: Span::new(0, 36),
                })),
                span: Span::new(0, 36),
            }),
            parser.parse_stmt(),
        );
    }

    #[test]
    fn parse_typed_let_stmt() {
        let (a, number) = intern_all!("a", "number");
        let mut parser = Parser::new("let a: ::number;");

        assert_eq!(
            Box::new(Stmt {
                kind: StmtKind::Let(Box::new(Local {
                    pat: Box::new(Pat {
                        kind: PatKind::Ident(
                            Mutability(false),
                            Ident {
                                name: a,
                                span: Span::new(4, 5)
                            }
                        ),
                        span: Span::new(4, 5),
                    }),
                    ty: Some(Box::new(TyPat {
                        kind: TyPatKind::Path(Path::Segs(thin_vec![PathSeg {
                            ident: Ident {
                                name: number,
                                span: Span::new(9, 15)
                            },
                            span: Span::new(7, 15),
                        }])),
                        span: Span::new(7, 15)
                    })),
                    val: None,
                })),
                span: Span::new(0, 16),
            }),
            parser.parse_stmt(),
        )
    }
}
