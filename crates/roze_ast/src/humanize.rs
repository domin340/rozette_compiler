use roze_span::Symbol;

use crate::{
    Expr, ExprKind, Lit, Pat, PatKind, Stmt, StmtKind,
    ast_decl::{Block, Label, Mutability, Path, PathSeg, TyPat, TyPatKind},
};
use std::fmt::{Display, Formatter, Result as FResult};

pub struct HumanDisplay<'v, Ctx: Copy, V: Sized + Human<Ctx = Ctx>> {
    v: &'v V,
    ctx: Ctx,
}

impl<'a, Ctx: Copy, V: Human<Ctx = Ctx>> Display for HumanDisplay<'a, Ctx, V> {
    fn fmt(&self, f: &mut Formatter<'_>) -> FResult {
        self.v.human_fmt(f, self.ctx)
    }
}

pub trait Human: Sized {
    type Ctx: Copy + Default;

    fn human_fmt(&self, f: &mut Formatter, ctx: Self::Ctx) -> FResult;

    fn to_human(&self, ctx: Self::Ctx) -> String {
        format!("{}", self.to_fmt(ctx))
    }

    fn to_human_default(&self) -> String {
        self.to_human(Self::Ctx::default())
    }

    fn to_fmt<'a>(&'a self, ctx: Self::Ctx) -> HumanDisplay<'a, Self::Ctx, Self> {
        HumanDisplay { v: self, ctx }
    }
}

impl Human for Expr {
    type Ctx = DefaultCtx;

    fn human_fmt(&self, f: &mut Formatter, ctx: Self::Ctx) -> FResult {
        expr(f, ctx, self)
    }
}

pub trait Spacer: Copy {
    /// Increments the amount of spaces in indentation level
    /// Returns the current amount of spaces given the indentation
    fn indent(&mut self);

    /// Decrements the amount of spaces in indentation level
    fn dedent(&mut self);

    /// Returns the current amount of spaces given the indentation
    fn cur_space(&self) -> usize;

    fn space(&self, f: &mut Formatter) -> FResult {
        pub const SPACE: &str = "                                                                                              ";
        let spaces = &SPACE[0..self.cur_space()];
        f.write_str(spaces)
    }

    fn nl(&self, f: &mut Formatter) -> FResult {
        f.write_str("\n")?;
        self.space(f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultCtx {
    pub per_space: u16,
    pub space: u16,
}

impl Default for DefaultCtx {
    fn default() -> Self {
        Self {
            per_space: 2,
            space: 0,
        }
    }
}

impl Spacer for DefaultCtx {
    fn cur_space(&self) -> usize {
        self.space as usize
    }

    fn indent(&mut self) {
        self.space += self.per_space;
    }

    fn dedent(&mut self) {
        self.space -= self.per_space;
    }
}

pub fn blk<S: Spacer>(
    f: &mut Formatter,
    mut c: S,
    name: &'static str,
    mut inner_f: impl FnMut(&mut Formatter, S) -> FResult,
) -> FResult {
    // start the block
    write!(f, "{name} {{")?;

    c.indent();
    c.nl(f)?;
    inner_f(f, c)?;

    c.dedent();
    c.nl(f)?;
    write!(f, "}}")
}

fn sym(f: &mut Formatter, s: &Symbol) -> FResult {
    f.write_str(Symbol::as_str(s))
}

fn label(f: &mut Formatter, label: &Label) -> FResult {
    sym(f, &label.name().name)
}

fn lit(f: &mut Formatter, lit: &Lit) -> FResult {
    match lit {
        Lit::Bool(b) => f.write_str(if *b { "true" } else { "false" }),
        Lit::Num(s) => sym(f, s),
        Lit::Str(s) => {
            write!(f, "\"")?;
            sym(f, s)?;
            write!(f, "\"")
        }
    }
}

fn stmt<S: Spacer>(f: &mut Formatter, c: S, stmt: &Stmt) -> FResult {
    match &stmt.kind {
        StmtKind::Expr(e) => blk(f, c, "Expr", |f, c| expr(f, c, e)),
        StmtKind::Semi(e) => blk(f, c, "Semi", |f, c| expr(f, c, e)),
        _ => todo!(),
    }
}

fn stmt_blk<S: Spacer>(f: &mut Formatter, c: S, b: &Block) -> FResult {
    blk(f, c, "Block", move |f, c| {
        if b.stmts.len() == 0 {
            return f.write_str("(empty)");
        }

        for (idx, stmt_item) in b.stmts.iter().enumerate() {
            if idx > 0 {
                c.nl(f)?;
            }
            stmt(f, c, stmt_item)?;
        }

        Ok(())
    })
}

fn path_segments(f: &mut Formatter, segs: &[PathSeg]) -> FResult {
    for (i, seg) in segs.iter().enumerate() {
        if i > 0 {
            f.write_str("::")?;
        }
        sym(f, &seg.ident.name)?;
    }

    Ok(())
}

fn path(f: &mut Formatter, p: &Path) -> FResult {
    match p {
        Path::Simple(ident) => sym(f, &ident.name),
        Path::Segs(segs) => path_segments(f, segs),
    }
}

fn pat<S: Spacer>(f: &mut Formatter, c: S, pat: &Pat) -> FResult {
    match &pat.kind {
        PatKind::Ident(mutability, ident) => blk(f, c, "PatIdent", |f, c| {
            if mutability == &Mutability::MUT {
                f.write_str("mut")?;
                c.nl(f)?;
            }

            sym(f, &ident.name)
        }),
        PatKind::Discard => f.write_str("PatDiscard"),
    }
}

fn ty_pat<S: Spacer>(f: &mut Formatter, c: S, pat: &TyPat) -> FResult {
    match &pat.kind {
        TyPatKind::Never => f.write_str("Never"),
        TyPatKind::Unit => f.write_str("TyUnit"),
        TyPatKind::Path(p) => blk(f, c, "Ty", |f, _| path(f, p)),
        TyPatKind::Tup(t) => blk(f, c, "TyTup", |f, c| {
            for (idx, ty) in t.iter().enumerate() {
                if idx > 0 {
                    c.nl(f)?;
                }
                ty_pat(f, c, ty)?;
            }
            Ok(())
        }),
    }
}

fn expr<S: Spacer>(f: &mut Formatter, c: S, e: &Expr) -> FResult {
    match &e.kind {
        ExprKind::Lit(l) => lit(f, l),
        ExprKind::Binary(lhs, op, rhs) => blk(f, c, "Binary", |f, c| {
            expr(f, c, lhs)?;
            c.nl(f)?;
            write!(f, "{op:?}")?;
            c.nl(f)?;
            expr(f, c, rhs)
        }),
        ExprKind::Unary(op, lhs) => blk(f, c, "Unary", |f, c| {
            write!(f, "{op:?}")?;
            c.nl(f)?;
            expr(f, c, lhs)
        }),
        ExprKind::Assign(lhs, rhs) => blk(f, c, "Assign", |f, c| {
            expr(f, c, lhs)?;
            c.nl(f)?;
            expr(f, c, rhs)
        }),
        ExprKind::Compound(lhs, op, rhs) => blk(f, c, "Compound", |f, c| {
            expr(f, c, lhs)?;
            c.nl(f)?;
            write!(f, "{op:?}")?;
            c.nl(f)?;
            expr(f, c, rhs)
        }),
        ExprKind::Ret(Some(v)) => blk(f, c, "Ret", |f, c| expr(f, c, v)),
        ExprKind::Ret(None) => f.write_str("Ret"),
        ExprKind::Break(l, e) => blk(f, c, "Break", |f, c| {
            if let Some(l) = l {
                label(f, l)?;
                c.nl(f)?;
            }

            if let Some(e) = e {
                expr(f, c, e)?;
            }

            Ok(())
        }),
        ExprKind::Continue(l) => blk(f, c, "Continue", |f, c| {
            if let Some(l) = l {
                label(f, l)?;
            }

            Ok(())
        }),
        ExprKind::Cast(value, ty) => blk(f, c, "Cast", |f, c| {
            expr(f, c, value)?;
            c.nl(f)?;
            ty_pat(f, c, ty)
        }),
        ExprKind::Range(start, end, kind) => blk(f, c, "Range", |f, c| {
            if let Some(start) = start {
                expr(f, c, start)?;
                c.nl(f)?;
            }

            write!(f, "{kind:?}")?;

            if let Some(end) = end {
                c.nl(f)?;
                expr(f, c, end)?;
            }

            Ok(())
        }),
        ExprKind::Block(blk_label, blk_expr) => {
            if let Some(blk_label) = blk_label {
                blk(f, c, "BlockExpr", |f, c| {
                    label(f, blk_label)?;
                    c.nl(f)?;
                    stmt_blk(f, c, blk_expr)
                })
            } else {
                stmt_blk(f, c, blk_expr)
            }
        }
        ExprKind::If(cond, cond_blk, else_expr) => blk(f, c, "If", |f, c| {
            expr(f, c, cond)?;
            c.nl(f)?;

            stmt_blk(f, c, cond_blk)?;

            if let Some(else_expr) = &else_expr {
                c.nl(f)?;
                expr(f, c, else_expr)?;
            }

            Ok(())
        }),
        ExprKind::For(loop_expr) => blk(f, c, "For", |f, c| {
            if let Some(loop_label) = &loop_expr.label {
                label(f, loop_label)?;
                c.nl(f)?;
            }
            pat(f, c, &loop_expr.pat)?;
            c.nl(f)?;
            expr(f, c, &loop_expr.iter)?;
            c.nl(f)?;
            stmt_blk(f, c, &loop_expr.blk)?;
            Ok(())
        }),
        ExprKind::Loop(loop_label, blk_expr) => blk(f, c, "Loop", |f, c| {
            if let Some(loop_label) = loop_label {
                label(f, loop_label)?;
                c.nl(f)?;
            }
            stmt_blk(f, c, blk_expr)
        }),
        ExprKind::While(loop_label, cond, blk_expr) => blk(f, c, "While", |f, c| {
            if let Some(loop_label) = loop_label {
                label(f, loop_label)?;
                c.nl(f)?;
            }
            expr(f, c, cond)?;
            stmt_blk(f, c, blk_expr)
        }),
        ExprKind::Tup(expressions) => blk(f, c, "Tup", |f, c| {
            for (idx, e) in expressions.iter().enumerate() {
                if idx > 0 {
                    c.nl(f)?;
                }
                expr(f, c, e)?;
            }

            Ok(())
        }),
        ExprKind::Paren(e) => blk(f, c, "Paren", |f, c| expr(f, c, e)),
        ExprKind::Unit => f.write_str("Unit"),
        ExprKind::Call(callee, args) => blk(f, c, "Call", |f, c| {
            expr(f, c, callee)?;
            for arg in args {
                c.nl(f)?;
                expr(f, c, arg)?;
            }
            Ok(())
        }),
        ExprKind::Path(p) => path(f, p),
    }
}

#[macro_export]
macro_rules! tree {
    (@ [$($i:tt)*]) => { "" };
    (@ [$($i:tt)*] :: $s:tt $($r:tt)*) => { tree!(@p [$($i)*] [:: $s] $($r)*) };
    (@ [$($i:tt)*] $s:tt $($r:tt)*) => { tree!(@p [$($i)*] [$s] $($r)*) };
    (@p [$($i:tt)*] [$($a:tt)*] :: $s:tt $($r:tt)*) => {
        tree!(@p [$($i)*] [$($a)* :: $s] $($r)*)
    };
    (@p [$($i:tt)*] [$($a:tt)*] { $($b:tt)* } $($r:tt)*) => {
        concat!($($i,)* $(stringify!($a),)* " {\n", tree!(@ ["  " $($i)*] $($b)*),
                $($i,)* "}\n", tree!(@ [$($i)*] $($r)*))
    };
    (@p [$($i:tt)*] [$($a:tt)*] $($r:tt)*) => {
        concat!($($i,)* $(stringify!($a),)* "\n", tree!(@ [$($i)*] $($r)*))
    };
    ($($t:tt)*) => { tree!(@ [] $($t)*).trim_end() };
}
