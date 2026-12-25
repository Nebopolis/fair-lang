//! What within its place a finding is about, by names and nodes.

use std::convert::Infallible;

use fair_base::{Name, NodePath, Word};
use fair_lang_base::{MapAll as _, MapVar};
use fair_sema::model::declared::{Any, Declared};
use fair_sema::model::handles::{Pair, State};
use fair_sema::model::machine::NamedStep;
use fair_syntax::NodeRef;

use crate::at::PlacesOf;

/// What within its place a finding is about, each node held as `P`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Subjects<P> {
    /// All of it.
    Whole,
    /// A declaration it names or holds: a field, a variant, a parameter.
    Name(NodePath),
    /// A part that is a node of its own: a transition, a case, a call.
    Node(P),
    /// A state of a machine, and an event it takes: a variant or an op.
    Pair { state: Name, event: Name },
    /// A step of a machine: one case of a transition, or a step the
    /// machine implies.
    Step(NamedStep<P>),
    /// What a declaration states, asked after a step of a machine.
    Rule { rule: NodePath, after: NamedStep<P> },
}

/// What within its place a finding is about: all of it, a declaration, a
/// part that is a node, a machine's pair or step, or what a declaration
/// states after a step. The checks state it with the nodes of the model,
/// and a reader holds it with each node placed.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Subject<P = NodeRef>(Subjects<P>);

impl<P> Subject<P> {
    /// All of the place.
    pub const WHOLE: Subject<P> = Subject(Subjects::Whole);

    /// A part that is a node of its own.
    pub const fn node(node: P) -> Subject<P> {
        todo!()
    }
}

impl Subject {
    /// A declaration, by its path.
    pub(crate) fn declared<K>(of: Declared<'_, K>) -> Subject {
        todo!()
    }

    /// A state of a machine, by its path.
    pub(crate) fn state(state: State<'_>) -> Subject {
        todo!()
    }

    /// A machine's pair, by the names of its state and event.
    pub(crate) fn pair(pair: Pair<'_>) -> Subject {
        todo!()
    }

    /// A machine's pair, by the names of its state and event.
    pub(crate) fn pair_named(state: &Name, event: &Name) -> Subject {
        todo!()
    }

    /// A step of a machine.
    pub(crate) const fn step(step: NamedStep<NodeRef>) -> Subject {
        todo!()
    }

    /// What the declaration `stated` states, asked after `step`.
    pub(crate) fn after(stated: Declared<'_, Any>, step: NamedStep<NodeRef>) -> Subject {
        todo!()
    }

    /// It with each node as `places` places it.
    pub(crate) fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> Subject<Q> {
        todo!()
    }

    /// Appends every syntax node reference embedded in this subject to `out`.
    pub(crate) fn push_nodes(&self, out: &mut Vec<NodeRef>) {
        todo!()
    }
}

/// `whole`, `name:a.b`, `node:` and a place, `pair:s>e`, `step:` and a
/// step, and `rule:r@` and a step.
impl<P: Word> Word for Subject<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use fair_base::{Name, NodePath, Word};

    use super::{Subject, Subjects};

    fn word(subject: &Subject<Name>) -> String {
        todo!()
    }

    #[test]
    fn each_subject_form_has_its_saved_word() {
        todo!()
    }
}
