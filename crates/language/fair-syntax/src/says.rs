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
        let tree = self.file(at.file)?.handles();
        let (types, params, result, by) = if let Some(id) = at.slot.of::<FnDecl>() {
            let (head, by) = match &tree.store.get(id).head.0 {
                Forks::Line(head, bound) => (head, bound_by(tree, bound.as_ref())?),
                Forks::Under(head, _) => (head, SaysBy::Cases),
                Forks::Failed(..) => return None,
            };
            let params = head.params.as_ref().map(Many::iter).into_iter().flatten();
            let params = params.map(|param| param_of(tree, param.name, Some(param.ty)));
            (&head.types, params.collect::<Option<_>>()?, head.result, by)
        } else if let Some(id) = at.slot.of::<MethodDecl>() {
            let (head, by) = match &tree.store.get(id).head.0 {
                Forks::Line(head, None) => (head, SaysBy::Nothing),
                Forks::Line(head, Some(bound)) => {
                    let by = match &bound.0 {
                        MethodBoundIs::Is(value) => value_by(tree, &value.0)?,
                        MethodBoundIs::Free(free) => free_by(tree, free)?,
                        MethodBoundIs::Frame(_) => SaysBy::Other,
                    };
                    (head, by)
                }
                Forks::Under(head, _) => (head, SaysBy::Cases),
                Forks::Failed(..) => return None,
            };
            let params = (head.params.iter()).map(|param| param_of(tree, param.name, param.ty));
            (&head.types, params.collect::<Option<_>>()?, head.result, by)
        } else if let Some(id) = at.slot.of::<RuleDecl>() {
            let head = HeadOf::head(tree.store.get(id)).ok()?;
            let by = SaysBy::Value(span(tree, head.then)?);
            (&None, Vec::new(), None, by)
        } else {
            let id = at.slot.of::<ConstDecl>()?;
            let head = HeadOf::head(tree.store.get(id)).ok()?;
            let by = bound_by(tree, Some(&head.is))?;
            (&None, Vec::new(), Some(head.ty), by)
        };
        Some(Says {
            types: type_names(tree, types.as_ref()),
            params,
            result: result
                .map(|ty| span(tree, ty))
                .map_or(Some(None), |at| at.map(Some))?,
            by,
        })
    }
}

fn span(tree: Tree<'_>, expr: Id<Expr>) -> Option<Span> {
    tree.span(Slot::from(expr))
}

fn type_names(tree: Tree<'_>, types: Option<&Many<TypeParamDecl>>) -> Vec<Name> {
    let each = types.map(Many::iter).into_iter().flatten();
    each.map(|ty| tree.store.get(ty.name).clone()).collect()
}

fn param_of(tree: Tree<'_>, name: Id<Name>, ty: Option<Id<Expr>>) -> Option<SaysParam> {
    let ty = match ty {
        Some(ty) => Some(span(tree, ty)?),
        None => None,
    };
    Some(SaysParam {
        name: tree.store.get(name).clone(),
        at: tree.span(Slot::from(name))?,
        ty,
    })
}

fn value_by(tree: Tree<'_>, value: &Valued) -> Option<SaysBy> {
    Some(match value {
        Valued::Expr(value) => SaysBy::Value(span(tree, *value)?),
        Valued::Hole(_) => SaysBy::Other,
    })
}

fn free_by(tree: Tree<'_>, free: &FreeDecl) -> Option<SaysBy> {
    Some(match &free.0 {
        Free::Keyed(_) => SaysBy::Other,
        Free::In(of) => SaysBy::Member {
            set: span(tree, of.set)?,
            refine: match of.refine {
                Some(refine) => Some(span(tree, refine)?),
                None => None,
            },
        },
    })
}

fn bound_by(tree: Tree<'_>, bound: Option<&BoundTo>) -> Option<SaysBy> {
    match bound.map(|bound| &bound.0) {
        None => Some(SaysBy::Nothing),
        Some(BoundExpr::Is(value)) => value_by(tree, &value.0),
        Some(BoundExpr::Free(free)) => free_by(tree, free),
    }
}
