//! Each body that may come back to itself, with what it leads to and what it hands on.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use fair_names::symbols::{Callable, Doer, Group as _, Routine, Sym};
use fair_syntax::NodeRef;
use fair_terms::{ArgRelation, BodyRead, Callee, HandsOn, RecursionCall, Walks};
use fair_types::asks::RefineId;
use fair_types::kind::TyId;

use super::Modelled;
use crate::circles::{Given, Source, names_end};
pub use crate::conditions::Condition;
use crate::conditions::{circular, running_given};
use crate::elaborated::HasTerms as _;

/// A body that may come back to itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Recurring {
    /// What a routine gives, and what its `do` list makes.
    Routine(Routine),
    /// A condition that a type asks of its values.
    Condition(Condition),
}

impl From<Recurring> for Sym {
    fn from(of: Recurring) -> Sym {
        match of {
            Recurring::Routine(of) => of.symbol(),
            Recurring::Condition(of) => of.into(),
        }
    }
}

/// What a body leads to that may come back to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeadsTo {
    /// What a call gives or makes.
    Called(Callee),
    /// A condition of a type, which a test for the type or a binder over it runs.
    Asked(Condition),
}

/// One way out of a body, with what of the body's parameters it hands on.
#[derive(Clone, Debug)]
pub struct Leads {
    /// What it leads to.
    pub to: LeadsTo,
    /// Source node of the expression that leads there.
    pub at: NodeRef,
    /// What it hands on: to a condition, `self` at place 0.
    pub hands_on: HandsOn,
}

impl Modelled {
    /// Each condition that a type of the design or of std asks of its values.
    pub fn conditions(&self) -> impl Iterator<Item = Condition> + '_ {
        let every = self.bodies().every::<RefineId>();
        every.map(|(of, _)| Condition::of(of, self.signed()))
    }

    /// Each call that the body `of` makes and each condition that it runs. A const, a
    /// declared value or a default that comes back to itself is an error of its own.
    #[must_use]
    pub fn leads(&self, of: Recurring) -> Vec<Leads> {
        let bodies = self.bodies();
        let read: Vec<RecursionCall> = match of {
            Recurring::Routine(of) => {
                let value = Callable::of(of.symbol()).and_then(|of| Some((of, bodies.sound(of)?)));
                let does = Doer::of(of.symbol()).and_then(|of| bodies.sound(of));
                let value = value.map_or_default(|(of, opened)| {
                    self.walking(Some(Given::Called(of)), |walks| {
                        opened.recursion_calls(walks)
                    })
                });
                // A `do` list makes each of its calls every time, so names that lead on lead
                // round.
                let does = does.map_or_default(|opened| {
                    self.walking(None, |walks| opened.recursion_calls(walks))
                });
                value.into_iter().chain(does).collect()
            }
            Recurring::Condition(of) => bodies.sound(of.of).map_or_default(|opened| {
                self.walking(Some(Given::Asked(of)), |walks| {
                    opened.recursion_calls(walks)
                })
            }),
        };
        read.into_iter().flat_map(|one| self.led_by(one)).collect()
    }

    /// What `read` gives of what the calls of a body hand on, where the names that the body
    /// `by` reads values by may end. With none, they do not.
    fn walking<'m, R>(&'m self, by: Option<Given>, read: impl FnOnce(Walks<'_, 'm>) -> R) -> R {
        let known = OnceCell::new();
        let names_end = || {
            by.is_some_and(|by| {
                *known.get_or_init(|| {
                    let source = Source {
                        bodies: self.bodies(),
                        signed: self.signed(),
                        vocab: self.vocab(),
                        running_given: self.running_given(),
                    };
                    names_end(by, source)
                })
            })
        };
        read(Walks {
            lists: &|call| self.lists(call, &[], &names_end),
            names_end: &names_end,
        })
    }

    /// Whether a condition that `ty` asks of its values leads back to itself, so that a test
    /// for the type may lead to another.
    #[must_use]
    pub fn tests_itself(&self, ty: TyId) -> bool {
        let asks = self.signed().asks(ty);
        asks.iter().any(|ask| self.is_circular(ask.refine))
    }

    /// Whether the condition of `refine`, or a body that it calls, leads back to it.
    #[must_use]
    pub fn is_circular(&self, refine: RefineId) -> bool {
        let circular = self.circular_conditions.get_or_init(|| {
            let calls = self.model.elaborated.calls();
            circular(self.bodies(), calls, self.running_given(), self.signed())
        });
        circular.contains(&refine)
    }

    fn running_given(&self) -> &BTreeSet<Callable> {
        (self.running_given).get_or_init(|| {
            let calls = self.model.elaborated.calls();
            running_given(self.bodies(), calls, self.signed(), self.vocab())
        })
    }

    fn led_by(&self, one: RecursionCall) -> Vec<Leads> {
        let RecursionCall { read, at, hands_on } = one;
        if let BodyRead::Call(callee) = read {
            let to = LeadsTo::Called(callee);
            return vec![Leads { to, at, hands_on }];
        }
        let run = Condition::run_by(read, self.running_given(), self.signed()).into_iter();
        run.map(|(of, is_whole)| {
            let of_a_part = |how: ArgRelation| ArgRelation::Strict.then(how);
            let hands_on = hands_on.iter().map(|(place, how)| {
                let how = if is_whole { *how } else { of_a_part(*how) };
                (*place, how)
            });
            Leads {
                to: LeadsTo::Asked(of),
                at,
                hands_on: hands_on.collect(),
            }
        })
        .collect()
    }

    /// Whether the type of the parameter of `of` at `at` keeps it at or above some number.
    #[must_use]
    pub fn keeps_above(&self, of: Recurring, at: usize) -> bool {
        let bodies = self.bodies();
        let ty = match of {
            Recurring::Routine(of) => {
                let value = Callable::of(of.symbol()).and_then(|of| bodies.sound(of));
                let does = Doer::of(of.symbol()).and_then(|of| bodies.sound(of));
                let params = value.map(|opened| opened.params());
                let params = params.or(does.map(|opened| opened.params()));
                params.and_then(|params| Some(params.get(at)?.ty()))
            }
            Recurring::Condition(of) => {
                let itself = bodies.sound(of.of).and_then(|opened| opened.itself());
                itself.map(fair_terms::LocalRef::ty)
            }
        };
        let asks = ty.map_or_default(|ty| self.signed().asks(ty)).into_iter();
        asks.filter(|ask| ask.path.is_empty())
            .filter_map(|ask| bodies.sound(ask.refine))
            .any(|cond| (cond.itself()).is_some_and(|itself| cond.root().keeps_above(itself)))
    }
}
