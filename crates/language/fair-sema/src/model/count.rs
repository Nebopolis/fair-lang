//! The numbers that `via ends_by` states: each call back to a function makes one less, so
//! the calls end.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText};
use fair_names::symbols::{Callable, Group as _, Sym};
use fair_terms::{ArgRelation, CallRef, LocalRef, TermRef};

use super::Modelled;
use super::declared::{Declared, kind};
use super::lines::AttrRef;
use crate::term::RecursionCall;

/// A number over what a function takes, which `via ends_by` on it states, or on a function
/// that calls it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Count<'m> {
    /// What states it.
    pub of: Declared<'m, kind::CallableDecl>,
    /// Its place among the numbers stated there.
    pub place: usize,
    /// The number.
    pub gives: TermRef<'m>,
    /// Each parameter it reads, with the place of the one of the function that it is.
    pub reads: Vec<(LocalRef<'m>, usize)>,
}

impl<'m> Count<'m> {
    /// This count, of the function that `call` calls: none where the call does not hand
    /// on unchanged each parameter it reads.
    #[must_use]
    pub fn taken_over(&self, call: &RecursionCall<'m>) -> Option<Count<'m>> {
        let symbols = self.of.owner().signed().names().symbols();
        // What its type parameters are is known of its own calls alone.
        if !symbols.type_params_of(self.of.id().into()).is_empty() {
            return None;
        }
        let handed = |from| {
            let mut to = call.hands_on.iter().filter(|((of, _), _)| *of == from);
            let (&(_, to), _) = to.find(|(_, held)| **held == ArgRelation::Equal)?;
            Some(to)
        };
        let reads = self.reads.iter();
        let reads = reads.map(|(local, from)| Some((*local, handed(*from)?)));
        Some(Count {
            reads: reads.collect::<Option<_>>()?,
            ..*self
        })
    }

    /// How a message names it.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let said = CitedText::new().text("the number that `via ends_by` on ");
        let said = said.then(&self.of.said()).text(" states");
        let mut stated = self.of.attrs().filter(AttrRef::states_a_count);
        if stated.nth(1).is_none() {
            return said;
        }
        said.text(&format!(" as number {}", self.place + 1))
    }

    /// Whether `other` is this count, of the same parameters.
    #[must_use]
    pub fn is(&self, other: &Count<'m>) -> bool {
        self.gives == other.gives && self.reads == other.reads
    }

    /// Whether the number calls `of`, itself or through the bodies it calls.
    #[must_use]
    pub fn calls(&self, of: Callable) -> bool {
        self.of.owner().calls_through([self.gives], of)
    }
}

/// A call between two functions that each have a count.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CountedCall<'m> {
    /// The function whose value makes it.
    pub by: Declared<'m, kind::CallableDecl>,
    /// The call.
    pub call: CallRef<'m>,
    /// What the function that makes it takes.
    pub params: Box<[LocalRef<'m>]>,
    /// The count of the function that makes it.
    pub from: Count<'m>,
    /// The count of the function it calls.
    pub to: Count<'m>,
}

impl<'m> Declared<'m, kind::CallableDecl> {
    /// Each `via ends_by` on it, with the count it states where that reads.
    #[must_use]
    pub fn ends_by(&self) -> Vec<(AttrRef<'m>, Option<Count<'m>>)> {
        let (model, vocab) = (self.model, self.model.vocab());
        let marks = self.attrs().filter(AttrRef::states_a_count);
        let read = |place: usize, mark: &AttrRef<'m>| {
            let gives = mark.gives(Declared::of(model, vocab.ends_by_count.symbol()))?;
            let read = gives.reads_locals();
            let is_read =
                |local: &LocalRef<'m>| read.as_ref().is_none_or(|all| all.contains(local));
            let params = mark.body()?.params().into_iter().zip(0..);
            Some(Count {
                of: *self,
                place,
                gives,
                reads: params.filter(|(local, _)| is_read(local)).collect(),
            })
        };
        let marks = marks.enumerate();
        marks.map(|(at, mark)| (mark, read(at, &mark))).collect()
    }

    /// The call `call` that its value makes, with its count and that of what it calls: none
    /// for a call of its `do` list, before which another may have changed what a count reads.
    #[must_use]
    pub fn counted(
        &self,
        call: CallRef<'m>,
        (from, to): (&Count<'m>, &Count<'m>),
    ) -> Option<CountedCall<'m>> {
        let value = self.sound()?;
        std::ptr::eq(value.root().body(), call.term.body()).then(|| CountedCall {
            by: *self,
            call,
            params: value.params(),
            from: from.clone(),
            to: to.clone(),
        })
    }
}

/// Functions that call each other and that are not shown to end: an equation of one that
/// does not can be false, and shows anything.
#[derive(PartialEq, Eq, Debug)]
pub struct Unended {
    functions: BTreeSet<Sym>,
    /// Each declaration that is shown by what may read one of them, or none for all.
    affected: Option<BTreeSet<Sym>>,
}

impl Unended {
    /// Whether `of` is one of them.
    #[must_use]
    pub fn is_one(&self, of: Sym) -> bool {
        self.functions.contains(&of)
    }

    /// Whether what shows something of `of` may rest on one of them.
    #[must_use]
    pub fn may_show(&self, of: Sym) -> bool {
        (self.affected.as_ref()).is_none_or(|affected| affected.contains(&of))
    }
}

impl Modelled {
    /// The functions `functions`, which call each other, while it is asked whether they end.
    #[must_use]
    pub fn unended(&self, functions: BTreeSet<Sym>) -> Unended {
        let affected = self.impact_graph().resting_on(&functions);
        Unended {
            functions,
            affected,
        }
    }
}
