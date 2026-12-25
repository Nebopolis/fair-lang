//! What each machine of a design rests on, and the errors that stand there.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang_base::{Diag, Diagnosed, Diags};
use fair_names::symbols::{Group as _, MachineId, RuleId, StandsIn, Sym};

use super::Modelled;

/// What each declaration of a design rests on: what its text names, and the rules it has.
struct Rests(BTreeMap<Sym, BTreeSet<Sym>>);

impl Rests {
    fn of(model: &Modelled) -> Rests {
        let names = model.signed().names();
        let ids = || names.symbols().design_ids();
        let mut rests = Rests(BTreeMap::new());
        for (named, written) in names.names_written() {
            let within = model.impact_graph().sym_around(model.span(written.node));
            if let Some(within) = within.filter(|_| !written.declares) {
                rests.add(within, named);
            }
        }
        for rule in ids().filter_map(RuleId::of) {
            match names.stands_in(rule) {
                StandsIn::Machine(of) => rests.add(of.symbol(), rule.symbol()),
                StandsIn::Routine(of) => rests.add(of.symbol(), rule.symbol()),
                // Nobody can tell which machine it is for.
                StandsIn::Design if names.names_no_machine(rule) => {
                    for machine in ids().filter_map(MachineId::of) {
                        rests.add(machine.symbol(), rule.symbol());
                    }
                }
                StandsIn::Design => {}
            }
        }
        rests
    }

    fn add(&mut self, from: Sym, on: Sym) {
        self.0.entry(from).or_default().insert(on);
    }

    /// `from` and what it rests on, to any depth.
    fn reach(&self, from: Sym) -> BTreeSet<Sym> {
        let mut reached = BTreeSet::from([from]);
        let mut open = vec![from];
        while let Some(sym) = open.pop() {
            for on in self.0.get(&sym).into_iter().flatten() {
                if reached.insert(*on) {
                    open.push(*on);
                }
            }
        }
        reached
    }
}

impl Modelled {
    /// The errors each machine of the design rests on, for each that rests on one: those of its
    /// own lines, of the rules for it, and of what these name, to any depth. Every machine rests
    /// on a rule whose `for` names no machine.
    #[must_use]
    pub fn machine_errors(&self) -> BTreeMap<MachineId, BTreeSet<&Diag>> {
        let all: Vec<&Diag> = errors(self).collect();
        if all.is_empty() {
            return BTreeMap::new();
        }
        let mut errors_at: BTreeMap<Sym, BTreeSet<&Diag>> = BTreeMap::new();
        for error in all {
            if let Some(sym) = self.impact_graph().sym_around(error.at()) {
                errors_at.entry(sym).or_default().insert(error);
            }
        }
        let rests = Rests::of(self);
        let machines = (self.signed().names().symbols().design_ids()).filter_map(MachineId::of);
        let each = machines.map(|machine| {
            let unread = self.machine(machine).and_then(Result::err);
            let mut held: BTreeSet<&Diag> = unread.into_iter().flat_map(errors).collect();
            for on in rests.reach(machine.symbol()) {
                held.extend(errors_at.get(&on).into_iter().flatten());
            }
            (machine, held)
        });
        each.filter(|(_, held)| !held.is_empty()).collect()
    }
}

/// Each error `held` holds.
fn errors(held: &(impl Diagnosed + ?Sized)) -> impl Iterator<Item = &Diag> {
    (Diags::of(held).into_iter()).filter(|diag| diag.severity().is_error())
}
