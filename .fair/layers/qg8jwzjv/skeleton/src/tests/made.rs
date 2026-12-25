//! A tree made without text is written as text that reads back, with the
//! groups and the bars it needs, or it is refused.

use fair_base::Name;
use fair_lang_base::{Diags, FileId, Id};

use crate::expression::{ExprKind, Valued, exprs};
use crate::forms::{BoundExpr, ConstHead, Decl, DeclIs, Marked, Top, TopLine};
use crate::ops::LogicOp;
use crate::tree::{FileTree, Grows, Line, Origin, Over};
use crate::{BoundTo, Expr, InfixOp, Language, PrefixOp, Spelling, Store, Tokens, ValueExpr};

/// The expression that is the name `name`.
fn named(name: Id<Name>) -> Expr {
    todo!()
}

/// The expression that is `op` between `left` and `right`.
fn infix(left: Id<Expr>, op: InfixOp, right: Id<Expr>) -> Expr {
    todo!()
}

/// The expression that is `op` before `of`.
fn prefix(op: PrefixOp, of: Id<Expr>) -> Expr {
    todo!()
}

/// The infix operator of the table spelled `spelling`.
fn spelled(spelling: &str) -> InfixOp {
    todo!()
}

fn name(store: &mut Store, word: &str) -> Id<Name> {
    todo!()
}

fn line(is: Top) -> Line<Top> {
    todo!()
}

/// The line `const c: t = VALUE`.
fn constant(store: &mut Store, value: Id<Expr>) -> Line<Top> {
    todo!()
}

#[test]
fn a_tree_made_without_text_is_written_as_text_that_reads_back_or_is_refused() {
    todo!()
}
