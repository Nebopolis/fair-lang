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
    /// Each: it is a fact of the outside world, and no goal asks it.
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
        Start {
            there: self.many().collect(),
            ..self.clone()
        }
    }

    /// The states the rule has to hold in, one at a time: one a run starts in,
    /// one it starts in with an instance of each machine that runs those it
    /// starts with alone, and one where an instance comes to each other.
    #[must_use]
    pub fn each(&self) -> Vec<Start<'m>> {
        let (later, first): (Vec<_>, Vec<_>) = self.many().partition(MachineRef::gains);
        let mut each = vec![self.clone()];
        each.extend(first.into_iter().map(|of| Start {
            there: vec![of],
            ..self.clone()
        }));
        if self.rules.last().is_some_and(|asked| !asked.ends) {
            let lasting = self.rules.iter().filter(|one| !one.ends);
            each.extend(later.into_iter().map(|of| Start {
                first: Vec::new(),
                there: vec![of],
                rules: lasting.clone().copied().collect(),
                machines: self.machines.clone(),
            }));
        }
        each
    }

    fn many(&self) -> impl Iterator<Item = MachineRef<'m>> + '_ {
        let runs_many = |of: &MachineRef<'m>| of.collection().is_some();
        self.machines.iter().copied().filter(runs_many)
    }

    /// Whether nothing but the rule asked says what the state is.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.rules.len() < 2 && self.machines.is_empty()
    }

    /// Whether another goal asks `rule` of a state a run starts in.
    #[must_use]
    pub fn is_asked_apart(&self, rule: RuleId) -> bool {
        let mut others = self.rules.iter().rev().skip(1);
        others.any(|one| one.rule == rule && one.is_asked)
    }

    /// Each rule and each machine it is of, in turn, with how it is of it.
    pub fn parts(&self) -> impl Iterator<Item = (Sym, [bool; 2])> + '_ {
        let machines = self.machines.iter();
        let machines = machines.map(|one| (one.declared().sym(), [one.gains(), one.ends()]));
        let rules = self.rules.iter();
        machines.chain(rules.map(|one| (one.rule.symbol(), [one.is_asked, one.ends])))
    }
}

impl MachineRule {
    /// Whether it is a rule of a state that a run of `machine` starts by: its
    /// own or one of no machine, and one that asks something.
    pub(super) fn is_at_start(&self, machine: MachineId, model: &Modelled) -> bool {
        self.over.is_state()
            && self.of.is_none_or(|of| of == machine)
            && !(model.not_asked(self.rule)).is_some_and(|not| not.allowed())
    }
}

impl<'m> MachineRef<'m> {
    /// Whether it runs one instance, which may exit.
    fn ends(&self) -> bool {
        self.collection().is_none() && self.steps().any(|step| step.exits())
    }

    /// Whether something in the design writes the whole of the collection it
    /// runs over, so that an instance may come after a run starts.
    fn gains(&self) -> bool {
        let Some(each) = self.collection() else {
            return false;
        };
        let adds = |reach: &Reach| reach.touches(|one| one.holds(each));
        adds(self.model.beside_steps())
            || self.model.modelled_machines().any(|machine| {
                let steps = &machine.of.steps;
                steps.ids().any(|id| adds(&steps.get(id).writes))
            })
    }

    /// What the rule `rule` of a state is asked with where a run of this machine
    /// starts: of the rules before it by name, those over what nothing changes
    /// and those the outside world answers for, each that reads a place it does, or that
    /// one of those does.
    #[must_use]
    pub fn starts_with(&self, rule: RuleId) -> Start<'m> {
        self.model.start_of(rule, Some(*self))
    }
}

impl Modelled {
    /// Why no goal asks the rule `rule`, none where one does.
    fn not_asked(&self, rule: RuleId) -> Option<NotAsked> {
        let viewed = self.bodies().view(rule)?;
        self.bodies().route(viewed).asked().err()
    }

    /// What the rule `rule` over what nothing changes is asked with, none where
    /// it is no such rule.
    #[must_use]
    pub fn rests_with(&self, rule: RuleId) -> Option<Start<'_>> {
        let mut all = self.at_starts().iter();
        all.any(|one| one.rule == rule && one.to == GivenTo::Later)
            .then(|| self.start_of(rule, None))
    }

    /// Each rule a goal asks of a state a run starts in, with what it is asked
    /// with.
    pub fn starts(&self) -> impl Iterator<Item = (Declared<'_, kind::Rule>, Start<'_>)> {
        let mut seen = BTreeSet::new();
        let machines = self.declared::<kind::Machine>();
        let machines = machines.filter_map(|machine| machine.model()?.ok());
        let ours = machines.flat_map(|of| of.start_rules().map(move |rule| (rule, of)));
        let ours = ours.filter(move |(rule, _)| seen.insert(rule.id()));
        let ours = ours.map(|(rule, of)| (rule, of.starts_with(rule.id())));
        let rest = self.unheld_rules();
        ours.chain(rest.filter_map(|rule| Some((rule, self.rests_with(rule.id())?))))
    }

    fn start_of<'m>(&'m self, rule: RuleId, machine: Option<MachineRef<'m>>) -> Start<'m> {
        let all = self.at_starts();
        let nth = all.iter().position(|one| one.rule == rule);
        let asked = nth.and_then(|nth| all.get(nth));
        // Where it is asked, each machine is in an initial state.
        let stands = |machine: &MachineRef<'m>| {
            let of = machine.of;
            of.each.as_ref().unwrap_or(&of.state)
        };
        let mut read: Reach = machine.iter().map(stands).cloned().collect();
        let mut left = Vec::with_capacity(all.len());
        for (at, one) in all.iter().enumerate() {
            let is_before = nth.is_some_and(|nth| at < nth);
            let is_given = match one.to {
                GivenTo::Every => true,
                GivenTo::Later => machine.is_some() || is_before,
                GivenTo::LaterOfMachines => machine.is_some() && is_before,
            };
            if Some(at) == nth {
                read.join(one.reads.clone());
            } else if is_given {
                left.push(one);
            }
        }
        let mut given = read.gather(left, |one| &one.reads);
        let symbols = self.signed().names().symbols();
        given.sort_by_key(|one| symbols.path(one.rule.symbol()));
        let rules = (given.into_iter().chain(asked)).map(|one| StartRule {
            rule: one.rule,
            each: one.of_each.and_then(|of| self.machine(of)?.ok()),
            is_asked: one.to != GivenTo::Every,
            ends: one.ends,
        });
        let is_read = |other: &MachineRef<'m>| {
            Some(*other) != machine && read.touches(|read| read.meets(stands(other)))
        };
        let others = self.modelled_machines().filter(is_read);
        let machines: Vec<_> = machine.into_iter().chain(others).collect();
        Start {
            first: machines.clone(),
            there: Vec::new(),
            rules: rules.collect(),
            machines,
        }
    }

    fn at_starts(&self) -> &[AtStart] {
        self.at_start.get_or_init(|| self.every_at_start())
    }

    /// The rules of a state each state a run starts in meets, by name.
    fn every_at_start(&self) -> Vec<AtStart> {
        let is_assumed = |rule| matches!(self.not_asked(rule), Some(NotAsked::Assumed));
        let given = |rule, to| if is_assumed(rule) { GivenTo::Every } else { to };
        let mut out: Vec<AtStart> = Vec::new();
        for machine in self.modelled_machines() {
            let of = machine.of;
            for held in &of.rules {
                let is_new = out.iter().all(|one| one.rule != held.rule);
                if !is_new || !held.is_at_start(of.machine, self) {
                    continue;
                }
                let one = machine.doer();
                let each = of.each.as_ref().filter(|_| held.of.is_some());
                let each = each.filter(|_| held.reads.touches(|read| read.meets(&one)));
                let mut reads = self.tied(&held.reads, of.instance);
                reads.join(each.cloned().into_iter().collect());
                out.push(AtStart {
                    rule: held.rule,
                    of_each: each.map(|_| of.machine),
                    reads,
                    to: given(held.rule, GivenTo::LaterOfMachines),
                    ends: held.of.is_some() && machine.ends(),
                });
            }
        }
        let at_rest = self.resting().into_iter().map(|(rule, reads)| AtStart {
            rule,
            of_each: None,
            reads: self.tied(&reads, None),
            to: given(rule, GivenTo::Later),
            ends: false,
        });
        out.extend(at_rest);
        let symbols = self.signed().names().symbols();
        out.sort_by_key(|one| symbols.path(one.rule.symbol()));
        out
    }

    /// `reads` with each place whose type holds a condition over one of them,
    /// `doer` being the type of the instance that is read.
    fn tied(&self, reads: &Reach, doer: Option<TyId>) -> Reach {
        let mut out = reads.clone();
        let sigs = self.signed().sigs();
        let ty = |place: &Place| field_ty(self, place.root().ty(sigs, doer)?, place.path());
        for read in reads.places().into_iter().flatten() {
            for (place, _, ask) in asked(self, read, ty) {
                out.add(place.under(&ask.fields_read()));
            }
        }
        out
    }
}
