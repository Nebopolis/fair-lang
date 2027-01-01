//! What within its place a finding is about, by names and nodes.

use std::convert::Infallible;

use fair_base::{Name, NodePath, Word};
use fair_lang_base::{MapAll as _, MapVar};
use fair_sema::model::declared::{Any, Declared};
use fair_sema::model::handles::{Pair, State};
use fair_sema::model::lifespan::NamedEnd;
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
    /// An end step of a lifespan.
    End(NamedEnd<P>),
    /// What a declaration states, asked across an end step of a lifespan.
    EndRule { rule: NodePath, after: NamedEnd<P> },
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
        Subject(Subjects::Node(node))
    }
}

impl Subject {
    /// A declaration, by its path.
    pub(crate) fn declared<K>(of: Declared<'_, K>) -> Subject {
        Subject(Subjects::Name(of.path()))
    }

    /// A state of a machine, by its path.
    pub(crate) fn state(state: State<'_>) -> Subject {
        Subject(Subjects::Name(state.path()))
    }

    /// A machine's pair, by the names of its state and event.
    pub(crate) fn pair(pair: Pair<'_>) -> Subject {
        Subject::pair_named(pair.state().name(), pair.event().name())
    }

    /// A machine's pair, by the names of its state and event.
    pub(crate) fn pair_named(state: &Name, event: &Name) -> Subject {
        Subject(Subjects::Pair {
            state: state.clone(),
            event: event.clone(),
        })
    }

    /// A step of a machine.
    pub(crate) const fn step(step: NamedStep<NodeRef>) -> Subject {
        Subject(Subjects::Step(step))
    }

    /// What the declaration `stated` states, asked after `step`.
    pub(crate) fn after(stated: Declared<'_, Any>, step: NamedStep<NodeRef>) -> Subject {
        Subject(Subjects::Rule {
            rule: stated.path(),
            after: step,
        })
    }

    /// An end step of a lifespan.
    pub(crate) const fn end(end: NamedEnd<NodeRef>) -> Subject {
        Subject(Subjects::End(end))
    }

    /// What the declaration `stated` states, asked across `end`.
    pub(crate) fn after_end(stated: Declared<'_, Any>, end: NamedEnd<NodeRef>) -> Subject {
        Subject(Subjects::EndRule {
            rule: stated.path(),
            after: end,
        })
    }

    /// It with each node as `places` places it.
    pub(crate) fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> Subject<Q> {
        struct MapNode<'a, P>(&'a mut P);

        impl<P: PlacesOf<Q>, Q> MapVar<NodeRef, Q> for MapNode<'_, P> {
            type Err = Infallible;

            fn var(&mut self, node: &NodeRef) -> Result<Q, Infallible> {
                Ok(self.0.node(*node))
            }
        }

        Subject(match &self.0 {
            Subjects::Whole => Subjects::Whole,
            Subjects::Name(path) => Subjects::Name(path.clone()),
            Subjects::Node(node) => Subjects::Node(places.node(*node)),
            Subjects::Pair { state, event } => Subjects::Pair {
                state: state.clone(),
                event: event.clone(),
            },
            Subjects::Step(step) => Subjects::Step(step.map_parts(&mut MapNode(places))),
            Subjects::Rule { rule, after } => Subjects::Rule {
                rule: rule.clone(),
                after: after.map_parts(&mut MapNode(places)),
            },
            Subjects::End(end) => Subjects::End(end.map_parts(&mut MapNode(places))),
            Subjects::EndRule { rule, after } => Subjects::EndRule {
                rule: rule.clone(),
                after: after.map_parts(&mut MapNode(places)),
            },
        })
    }

    /// Appends every syntax node reference embedded in this subject to `out`.
    pub(crate) fn push_nodes(&self, out: &mut Vec<NodeRef>) {
        struct Collect<'a>(&'a mut Vec<NodeRef>);

        impl MapVar<NodeRef, ()> for Collect<'_> {
            type Err = Infallible;

            fn var(&mut self, node: &NodeRef) -> Result<(), Infallible> {
                self.0.push(*node);
                Ok(())
            }
        }

        match &self.0 {
            Subjects::Whole | Subjects::Name(_) | Subjects::Pair { .. } => {}
            Subjects::Node(node) => out.push(*node),
            Subjects::Step(step) => {
                let _ = step.map_parts(&mut Collect(out));
            }
            Subjects::Rule { after, .. } => {
                let _ = after.map_parts(&mut Collect(out));
            }
            Subjects::End(end) => {
                let _ = end.map_parts(&mut Collect(out));
            }
            Subjects::EndRule { after, .. } => {
                let _ = after.map_parts(&mut Collect(out));
            }
        }
    }
}

/// `whole`, `name:a.b`, `node:` and a place, `pair:s>e`, `step:` and a
/// step, and `rule:r@` and a step.
impl<P: Word> Word for Subject<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| match &self.0 {
            Subjects::Whole => f.write_str("whole"),
            Subjects::Name(path) => write!(f, "name:{}", path.word()),
            Subjects::Node(place) => write!(f, "node:{}", place.word()),
            Subjects::Pair { state, event } => {
                write!(f, "pair:{}>{}", state.word(), event.word())
            }
            Subjects::Step(step) => write!(f, "step:{}", step.word()),
            Subjects::Rule { rule, after } => write!(f, "rule:{}@{}", rule.word(), after.word()),
            Subjects::End(end) => write!(f, "end:{}", end.word()),
            Subjects::EndRule { rule, after } => {
                write!(f, "rule:{}@end:{}", rule.word(), after.word())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use fair_base::{Name, NodePath, Word};

    use super::{Subject, Subjects};

    fn word(subject: &Subject<Name>) -> String {
        subject.word().to_string()
    }

    #[test]
    fn each_subject_form_has_its_saved_word() {
        let path = NodePath::under(
            vec![fair_base::fixed!(Name, "a")],
            fair_base::fixed!(Name, "b"),
        );
        assert_eq!(word(&Subject::WHOLE), "whole");
        assert_eq!(word(&Subject(Subjects::Name(path))), "name:a.b");
        assert_eq!(word(&Subject::node(fair_base::fixed!(Name, "n"))), "node:n");
        let pair = Subjects::Pair {
            state: fair_base::fixed!(Name, "s"),
            event: fair_base::fixed!(Name, "e"),
        };
        assert_eq!(word(&Subject(pair)), "pair:s>e");
    }
}
