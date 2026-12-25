//! What a run starts with: the rules of a state each state it starts in meets,
//! and of those, the ones that bear on a rule through the places they read.

use std::collections::BTreeSet;

use fair_names::symbols::{Group as _, MachineId, RuleId, Sym};
use fair_types::kind::TyId;

use super::Modelled;
use super::declared::{Declared, kind};
use super::handles::{MachineRef, asked, field_ty};
use super::machine::MachineRule;
use super::place::{Place, Reach};
use crate::route::NotAsked;

/// Which rules a rule is given to where a run starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GivenTo {
    /// Each: it is taken by assumption, and no goal asks it.
    Every,
    /// Each of a machine, and those of its own kind after it by name: nothing
    /// in the design changes what it reads.
    Later,
    /// Those of a machine after it by name.
    LaterOfMachines,
}

/// A rule of a state that each state a run starts in meets.
#[derive(Clone, Debug)]
pub(super) struct AtStart {
    rule: RuleId,
    /// The machine it stands under where that runs many instances and the rule
    /// reads the one it is of.
    of_each: Option<MachineId>,
    /// The places it reads, the instances it is of and what a type holds to a
    /// condition with one of them among them.
    reads: Reach,
    to: GivenTo,
    /// Whether it stands under a machine with one instance that may exit, after
    /// which it need not hold.
    ends: bool,
}

/// A rule of a state, as it is given where a run starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StartRule<'m> {
    /// The rule.
    pub rule: RuleId,
    /// The machine it stands under where that runs many instances and the rule
    /// reads the one it is of.
    pub each: Option<MachineRef<'m>>,
    /// Whether a goal asks it of the states a run starts in.
    is_asked: bool,
    /// Whether a run may come to where it need not hold.
    ends: bool,
}

/// One state a rule has to hold in for a run to start, and the rules of a state
/// that bear on it there.
#[derive(Clone, Debug)]
pub struct Start<'m> {
    /// The machines in an initial state, each instance of one that runs many.
    pub first: Vec<MachineRef<'m>>,
    /// The machines that run many instances and have one there, in an initial
    /// state.
    pub there: Vec<MachineRef<'m>>,
    /// The rules given, the one asked last.
    pub rules: Vec<StartRule<'m>>,
    /// The machines the rules read, the one asked first.
    machines: Vec<MachineRef<'m>>,
}

impl<'m> Start<'m> {
    /// It with an instance of each machine that runs many, which holds only
    /// where each of [`Start::each`] does.
    #[must_use]
    pub fn at_once(&self) -> Start<'m> {
        todo!()
    }

    /// The states the rule has to hold in, one at a time: one a run starts in,
    /// one it starts in with an instance of each machine that runs those it
    /// starts with alone, and one where an instance comes to each other.
    #[must_use]
    pub fn each(&self) -> Vec<Start<'m>> {
        todo!()
    }

    fn many(&self) -> impl Iterator<Item = MachineRef<'m>> + '_ {
        todo!()
    }

    /// Whether nothing but the rule asked says what the state is.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        todo!()
    }

    /// Whether another goal asks `rule` of a state a run starts in.
    #[must_use]
    pub fn is_asked_apart(&self, rule: RuleId) -> bool {
        todo!()
    }

    /// Each rule and each machine it is of, in turn, with how it is of it.
    pub fn parts(&self) -> impl Iterator<Item = (Sym, [bool; 2])> + '_ {
        todo!()
    }
}

impl MachineRule {
    /// Whether it is a rule of a state that a run of `machine` starts by: its
    /// own or one of no machine, and one that asks something.
    pub(super) fn is_at_start(&self, machine: MachineId, model: &Modelled) -> bool {
        todo!()
    }
}

impl<'m> MachineRef<'m> {
    /// Whether it runs one instance, which may exit.
    fn ends(&self) -> bool {
        todo!()
    }

    /// Whether something in the design writes the whole of the collection it
    /// runs over, so that an instance may come after a run starts.
    fn gains(&self) -> bool {
        todo!()
    }

    /// What the rule `rule` of a state is asked with where a run of this machine
    /// starts: of the rules before it by name, those over what nothing changes
    /// and those taken by assumption, each that reads a place it does, or that
    /// one of those does.
    #[must_use]
    pub fn starts_with(&self, rule: RuleId) -> Start<'m> {
        todo!()
    }
}

impl Modelled {
    /// Why no goal asks the rule `rule`, none where one does.
    fn not_asked(&self, rule: RuleId) -> Option<NotAsked> {
        todo!()
    }

    /// What the rule `rule` over what nothing changes is asked with, none where
    /// it is no such rule.
    #[must_use]
    pub fn rests_with(&self, rule: RuleId) -> Option<Start<'_>> {
        todo!()
    }

    /// Each rule a goal asks of a state a run starts in, with what it is asked
    /// with.
    pub fn starts(&self) -> impl Iterator<Item = (Declared<'_, kind::Rule>, Start<'_>)> {
        todo!()
    }

    fn start_of<'m>(&'m self, rule: RuleId, machine: Option<MachineRef<'m>>) -> Start<'m> {
        todo!()
    }

    fn at_starts(&self) -> &[AtStart] {
        todo!()
    }

    /// The rules of a state each state a run starts in meets, by name.
    fn every_at_start(&self) -> Vec<AtStart> {
        todo!()
    }

    /// `reads` with each place whose type holds a condition over one of them,
    /// `doer` being the type of the instance that is read.
    fn tied(&self, reads: &Reach, doer: Option<TyId>) -> Reach {
        todo!()
    }
}
