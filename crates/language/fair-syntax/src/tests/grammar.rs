//! A small grammar to plant conflicts in: an expression of names, fields
//! and sums, and an enum line with subset lines under it.

use fair_base::Name;
use fair_lang_base::{Diagnosed, Id};

use crate::climb::{Applied, Applies};
use crate::ops::Level;
use crate::shape::{Compose, First, Hole, Ident, Link, LinkReading, More, OnLink};
use crate::tree::{Grows, Holds};
use crate::{
    Build, Choice, InfixOp, Kw, Lit, Nodes, Origin, Over, PrefixOp, Punct, ShapeRead, Write, rule,
};

#[derive(Default, Debug, Diagnosed)]
pub(crate) struct Store {
    pub names: Nodes<Name>,
    pub exprs: Nodes<Expr>,
}

impl Holds<Name> for Store {
    fn nodes(&self) -> &Nodes<Name> {
        &self.names
    }
}

impl Grows<Name> for Store {
    fn nodes_mut(&mut self) -> &mut Nodes<Name> {
        &mut self.names
    }
}

pub(super) fn mark(sym: Punct) -> Lit {
    Lit::sym(sym)
}

pub(super) fn comma() -> Lit {
    mark(Punct::Comma)
}

pub(super) fn expr() -> Hole<ExprRule> {
    Hole::new()
}

#[derive(Debug, Diagnosed)]
pub(crate) enum Expr {
    Name(Id<Name>),
    Field(Id<Expr>, Id<Name>),
    Infix(Id<Expr>, InfixOp, Id<Expr>),
}

#[derive(Choice)]
#[choice(store = Store, shape = SuffixShape)]
pub(crate) enum Suffix {
    #[arm(mark(Punct::Period).before(Ident))]
    Field(Id<Name>),
}

impl Build<Store, Link<Id<Expr>, Id<Name>, Suffix>> for Id<Expr> {
    fn build(link: Link<Id<Expr>, Id<Name>, Suffix>, at: Origin, store: &mut Store) -> Id<Expr> {
        let node = link.visit(&mut Linked);
        store.exprs.alloc(node, at)
    }

    fn pieces(&self, store: &Store) -> Link<Id<Expr>, Id<Name>, Suffix> {
        match store.exprs.get(*self) {
            Expr::Name(name) => Link::first(*name),
            Expr::Field(of, field) => Link::more(*of, Suffix::Field(*field)),
            // The grammar has no group, and no test writes with it.
            Expr::Infix(left, ..) => left.pieces(store),
        }
    }
}

/// The expression a link of the chain is.
struct Linked;

impl LinkReading for Linked {
    type Out = Expr;
}

impl OnLink<First<Id<Name>>> for Linked {
    fn on_link(&mut self, First(name): First<Id<Name>>) -> Expr {
        Expr::Name(name)
    }
}

impl OnLink<More<Id<Expr>, Suffix>> for Linked {
    fn on_link(&mut self, More(of, Suffix::Field(field)): More<Id<Expr>, Suffix>) -> Expr {
        Expr::Field(of, field)
    }
}

impl Applies<Store> for Id<Expr> {
    fn infix(left: Id<Expr>, op: InfixOp, right: Id<Expr>, at: Origin, store: &mut Store) -> Self {
        store.exprs.alloc(Expr::Infix(left, op, right), at)
    }

    fn prefix(_: PrefixOp, of: Id<Expr>, _: Origin, _: &mut Store) -> Id<Expr> {
        of
    }

    fn applied(self, store: &Store) -> Applied<Id<Expr>> {
        match store.exprs.get(self) {
            Expr::Infix(left, op, right) => Applied::Infix(*left, *op, *right),
            Expr::Name(_) | Expr::Field(..) => Applied::Operand,
        }
    }
}

rule! { pub(super) PostRule in Store = "POST": Id<Expr> => Ident.chain(SuffixShape) }
rule! { pub(super) ExprRule in Store = "EXPR": Id<Expr> => Hole::<PostRule>::new().infix(Level::ADD) }

pub(super) type EnumDecl = Over<Id<Name>, Id<Name>>;

pub(super) fn enumeration() -> impl ShapeRead<Store, Out = EnumDecl> + Write<Store> {
    Lit::kw(Kw::Enum)
        .before(Ident)
        .over(Lit::kw(Kw::Subset).before(Ident))
}
