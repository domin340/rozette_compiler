use crate::{
    Pat, PatKind,
    ast_decl::{Mutability, TyPat, TyPatKind},
    parser::Parser,
};
use TokenKind::*;
use roze_lexer::TokenKind;
use thin_vec::ThinVec;

impl Parser<'_> {
    pub(crate) fn parse_pat(&mut self) -> Box<Pat> {
        let token = self.token();
        self.advance();

        let pat_kind = match token.kind {
            k @ (Mut | Ident) => {
                let m = if k == Mut {
                    self.expect(Ident);
                    Mutability::MUT
                } else {
                    Mutability::IMMUT
                };

                let ident = self.intern_ident(&self.prev);
                PatKind::Ident(m, ident.into())
            }
            Underscore => PatKind::Discard,
            k => panic!("Unexpected token: {k} while parsing pattern"),
        };

        Box::new(Pat {
            kind: pat_kind,
            span: self.record_span(token.start),
        })
    }

    fn parse_tupled_types(&mut self) -> ThinVec<Box<TyPat>> {
        debug_assert_eq!(self.prev.kind, LParen);
        self.parse_terminated(Comma, RParen, Self::parse_ty_pat)
    }

    pub(crate) fn parse_ty_pat(&mut self) -> Box<TyPat> {
        let token = self.token();

        let ty_kind = match token.kind {
            ColonColon | Ident => TyPatKind::Path(self.parse_path()),
            Exclamation => {
                self.advance();
                TyPatKind::Never
            }
            LParen => {
                self.advance();
                if self.check(RParen) {
                    TyPatKind::Unit
                } else {
                    TyPatKind::Tup(self.parse_tupled_types())
                }
            }
            k => {
                self.advance();
                panic!("Unexpected token: {k} while parsing type pattern");
            }
        };

        Box::new(TyPat {
            kind: ty_kind,
            span: self.record_span(token.start),
        })
    }
}
