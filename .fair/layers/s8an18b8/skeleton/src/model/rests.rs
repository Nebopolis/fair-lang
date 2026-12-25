//! What each machine of a design rests on, and the errors that stand there.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang_base::{Diag, Diagnosed, Diags};
use fair_names::symbols::{Group as _, MachineId, RuleId, StandsIn, Sym};

use super::Modelled;

/// What each declaration of a design rests on: what its text names, and the rules it has.
struct Rests(BTreeMap<Sym, BTreeSet<Sym>>);

impl Rests {
    fn of(model: &Modelled) -> Rests {
        todo!()
    }

    fn add(&mut self, from: Sym, on: Sym) {
        todo!()
    }

    /// `from` and what it rests on, to any depth.
    fn reach(&self, from: Sym) -> BTreeSet<Sym> {
        todo!()
    }
}

impl Modelled {
    /// The errors each machine of the design rests on, for each that rests on one: those of its
    /// own lines, of the rules for it, and of what these name, to any depth. Every machine rests
    /// on a rule whose `for` names no machine.
    #[must_use]
    pub fn machine_errors(&self) -> BTreeMap<MachineId, BTreeSet<&Diag>> {
        todo!()
    }
}

/// Each error `held` holds.
fn errors(held: &(impl Diagnosed + ?Sized)) -> impl Iterator<Item = &Diag> {
    todo!()
}
