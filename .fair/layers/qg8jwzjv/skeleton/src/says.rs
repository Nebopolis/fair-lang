//! Where a function, an inherent op, a rule or a const states its
//! expressions, and the parts of its head they are read over.

use fair_base::Name;
use fair_lang_base::{Id, Span};

use crate::expression::{Expr, Valued};
use crate::forms::seal::HeadOf;
use crate::forms::{
    BoundExpr, BoundTo, ConstDecl, FnDecl, Free, FreeDecl, MethodBoundIs, MethodDecl, RuleDecl,
    TypeParamDecl,
};
use crate::handle::Tree;
use crate::parsed::Parsed;
use crate::store::{NodeRef, Slot};
use crate::tree::{Forks, Many};

/// The expressions one declaration states, each by its bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Says {
    /// The names of its type parameters.
    pub types: Vec<Name>,
    /// Its parameters, in order.
    pub params: Vec<SaysParam>,
    /// The type of what it gives, where written.
    pub result: Option<Span>,
    /// What it states of what it gives.
    pub by: SaysBy,
}

/// One parameter of a declaration.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SaysParam {
    /// Its name.
    pub name: Name,
    /// Where its name is written.
    pub at: Span,
    /// Its type, none for the `self` an op is asked of.
    pub ty: Option<Span>,
}

/// How a declaration states what it gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaysBy {
    /// `= e`, or what a rule states.
    Value(Span),
    /// `∈ S where P`.
    Member {
        /// The set or type it is a member of.
        set: Span,
        /// What holds of it.
        refine: Option<Span>,
    },
    /// Case lines.
    Cases,
    /// Nothing on its line.
    Nothing,
    /// A hole, a frame, or a least or greatest member.
    Other,
}

impl Parsed {
    /// What the function, inherent op, rule or const at `at` states, none for
    /// another node and for one whose head did not read.
    #[must_use]
    pub fn says(&self, at: NodeRef) -> Option<Says> {
        todo!()
    }
}

fn span(tree: Tree<'_>, expr: Id<Expr>) -> Option<Span> {
    todo!()
}

fn type_names(tree: Tree<'_>, types: Option<&Many<TypeParamDecl>>) -> Vec<Name> {
    todo!()
}

fn param_of(tree: Tree<'_>, name: Id<Name>, ty: Option<Id<Expr>>) -> Option<SaysParam> {
    todo!()
}

fn value_by(tree: Tree<'_>, value: &Valued) -> Option<SaysBy> {
    todo!()
}

fn free_by(tree: Tree<'_>, free: &FreeDecl) -> Option<SaysBy> {
    todo!()
}

fn bound_by(tree: Tree<'_>, bound: Option<&BoundTo>) -> Option<SaysBy> {
    todo!()
}
