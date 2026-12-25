//! What a call of an effect or an op reaches: the one walk of the calls a step makes, which the
//! flow table and the model both ask. It reads the effects' signatures, the attributes in effect
//! and the elaborated bodies, all of which stand before the flow table is built.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::HasTypes;
use crate::elaborated::{Elaborated, HasTerms};
use crate::form::BodyKey;
use fair_names::symbols::{Doer, Group as _, Holder, OpId, Routine, RuleId, Sym};
use fair_terms::{Callee, ReadBy};

use super::applied::Applied;
use super::effects::Effects;

/// How many calls reach a body, which the step waits for and which it does not.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Times {
    pub(super) waited: u32,
    pub(super) unwaited: u32,
}

impl Times {
    pub(super) fn add(&mut self, other: Times) {
        todo!()
    }
}

/// What one call of an effect or op reaches, asked once for each callee: the bodies its calls
/// are written in, and what it waits on.
#[derive(Clone, Default, Debug)]
pub(super) struct Reached {
    /// Each body, with how many calls reach it. A body is waited for where no `process.detached`
    /// or `clock.blocking` effect is on the path to it.
    pub(super) bodies: BTreeMap<BodyKey, Times>,
    /// Each op or effect it waits on, in the order reached, with whether it blocks and how many
    /// calls wait on it: an op answers, a `clock.blocking` effect is one call that each call of
    /// it waits for. A detached op or effect is not waited for, nor is what it calls.
    pub(super) waits: Vec<(Sym, bool, u32)>,
}

impl Reached {
    fn body(&mut self, body: BodyKey, waited: bool) {
        todo!()
    }

    /// Takes in what one call inside it reaches: its bodies as waited only where this is, and
    /// what it waits on where this call is not cut off.
    fn take(&mut self, inside: &Reached, waited: bool) {
        todo!()
    }
}

/// The walk, remembering each callee's answer so that no chain of effects is walked twice.
pub(super) struct Reaching<'a> {
    typed: &'a Elaborated,
    applied: &'a Applied,
    effects: &'a Effects,
    known: BTreeMap<Callee, Rc<Reached>>,
    open: BTreeSet<Callee>,
}

impl<'a> Reaching<'a> {
    pub(super) fn new(
        typed: &'a Elaborated,
        applied: &'a Applied,
        effects: &'a Effects,
    ) -> Reaching<'a> {
        todo!()
    }

    /// What a call of `callee` reaches; a callee already being walked reaches nothing again.
    pub(super) fn of(&mut self, callee: Callee) -> Rc<Reached> {
        todo!()
    }

    fn walk(&mut self, callee: Callee) -> Reached {
        todo!()
    }

    /// The rules of the contract of `op`, which each call of it through its interface makes.
    fn contract(&self, op: OpId) -> Vec<RuleId> {
        todo!()
    }

    /// Whether `callee` is an op or effect marked `process.detached`.
    fn detached(&self, callee: Callee) -> bool {
        todo!()
    }

    /// Whether `callee` is an effect marked `clock.blocking`.
    fn blocks(&self, callee: Callee) -> bool {
        todo!()
    }

    /// The callees a step makes in the body of the effect or definition `callee`: its `do`
    /// list and the calls its rules name.
    fn nested(&self, callee: Callee) -> Vec<Callee> {
        todo!()
    }

    /// The callees the `when` and `then` of `rules` name, less the calls a rule only reads.
    fn named(&self, rules: &[RuleId]) -> Vec<Callee> {
        todo!()
    }
}
