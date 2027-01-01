//! What the type of a place asks of a value that a call writes there whole,
//! where the value's own type asks it too: every value of a type is within
//! it, so the step is not asked it again. Nor is it asked of a place that no
//! rule on the call says anything of.

use std::collections::{BTreeSet, HashSet};

use fair_names::symbols::Callable;
use fair_terms::{Becomes, Callee, Form, Logic, Operation, PlaceRef, TermRef};
use fair_types::asks::Ask;
use fair_types::kind::TyId;

use super::Modelled;
use super::effects::Site;
use super::handles::{AskedAt, AskedStep, asked_at};
use super::place::{Part, Place, Reach};
use crate::term::Contract;

impl Modelled {
    /// Each refinement that the call at `site` leaves true by the type alone
    /// of a value it writes: one that a rule on the call says is what a place
    /// holds after it.
    pub(super) fn left_by_type(&self, site: &Site) -> BTreeSet<AskedAt> {
        let mut left = BTreeSet::new();
        let footprint = self.model().effects.try_signature(site.callee());
        let rules = footprint.map_or(&[][..], |footprint| footprint.rules());
        for viewed in rules.iter().filter_map(|rule| self.bodies().view(*rule)) {
            let route = self.bodies().route(viewed);
            let Ok((contract, _)) = route.asked() else {
                continue;
            };
            if contract.when().is_none() && viewed.parts().parts.callee() == Some(site.callee()) {
                self.left_by(contract, site, &mut left);
            }
        }
        left
    }

    /// What the rules on the call at `site` say of what it leaves. None where they alone do
    /// not say it, as where the call makes others, whose rules say it too.
    pub(super) fn said_after(&self, site: &Site) -> Option<SaidAfter> {
        let callee = site.callee();
        let footprint = self.model().effects.try_signature(callee)?;
        if footprint.lists_calls() || matches!(callee, Callee::Provided(_)) {
            return None;
        }
        let mut said = Vec::new();
        for rule in footprint.rules().iter().chain(footprint.allows()) {
            let viewed = self.bodies().view(*rule)?;
            let (contract, _) = self.bodies().route(viewed).asked().ok()?;
            let is_of_call = viewed.parts().parts.callee() == Some(callee);
            if !is_of_call || self.names_calls(contract.then()) {
                return None;
            }
            for (place, read, asked, becomes) in stated_after(self, contract.then()) {
                let is_typed = becomes.is_some_and(|becomes| match becomes {
                    Becomes::Value(value) => {
                        is_of_before(contract, value) && self.signed().fits(value.own_ty(), asked)
                    }
                    Becomes::Any(ty) => self.signed().fits(ty, asked),
                });
                let mut place = Place::of(&place, &Place::doer())?;
                if let Some(fn_id) = read {
                    place = place.under(&[Part::Read(fn_id)]);
                }
                let place = self.model().effects.canon_place(place);
                let carried = site.carry(&Reach::of_places(BTreeSet::from([place])), true);
                said.extend(carried.places()?.iter().map(|one| (one.clone(), is_typed)));
            }
        }
        Some(SaidAfter(said))
    }

    /// Whether `t`, as a rule that holds makes it, names a call of the step
    /// through the body of a function it calls.
    #[must_use]
    pub fn names_calls(&self, t: TermRef<'_>) -> bool {
        let mut seen = HashSet::new();
        let mut names = |t: TermRef<'_>| {
            let made = t.calls_made(self.signed()).into_iter();
            let made = made
                .filter(|(_, made, _)| *made)
                .map(|(call, ..)| call.callee);
            let mut through = Vec::new();
            for callee in made {
                match callee {
                    Callee::Made(_) => return Err(()),
                    Callee::Fn(of) if seen.insert(of) => through.push(of),
                    Callee::Fn(_) | Callee::Method(_) | Callee::Provided(_) => {}
                }
            }
            Ok(through)
        };
        let Ok(mut open) = names(t) else {
            return true;
        };
        while let Some(of) = open.pop() {
            let Ok(Some(body)) = self.bodies().open(Callable::Fn(of)) else {
                continue;
            };
            match names(body.root()) {
                Ok(through) => open.extend(through),
                Err(()) => return true,
            }
        }
        false
    }

    fn left_by(&self, contract: Contract<'_>, site: &Site, left: &mut BTreeSet<AskedAt>) {
        let outcomes = contract.then().conjuncts().into_iter();
        for (after, becomes) in outcomes.filter_map(TermRef::outcome) {
            let Some((place, read, asked)) = outcome_place(self, after) else {
                continue;
            };
            let is_typed = match becomes {
                Becomes::Value(value) => {
                    is_of_before(contract, value) && self.signed().fits(value.own_ty(), asked)
                }
                Becomes::Any(ty) => self.signed().fits(ty, asked),
            };
            if !is_typed {
                continue;
            }
            let place = Place::of(&place, &Place::doer()).map(|p| {
                let p = match read {
                    Some(fn_id) => p.under(&[Part::Read(fn_id)]),
                    None => p,
                };
                self.model().effects.canon_place(p)
            });
            let place = Reach::of_places(place.into_iter().collect());
            for place in site.carry(&place, true).places().into_iter().flatten() {
                let asks = self.signed().asks(asked);
                left.extend(asks.iter().map(|ask| asked_at(place, ask)));
            }
        }
    }
}

/// Each place the rules of a call say something of as it leaves it, with whether that is a
/// value of the place's type by its own. What the call leaves in any other place is a value
/// of its type.
pub(super) struct SaidAfter(Vec<(Place, bool)>);

impl SaidAfter {
    /// Whether the call may leave `ask`, of `place`, whose type asks it, false.
    pub(super) fn may_break(&self, place: &Place, ask: &Ask) -> bool {
        let (root, way, _) = asked_at(place, ask);
        self.0.iter().any(|(said, is_typed)| {
            let path: Vec<AskedStep> = said
                .path()
                .iter()
                .copied()
                .map(AskedStep::of_part)
                .collect();
            let is_within = way.starts_with(&path);
            said.root() == root
                && if is_within {
                    !is_typed
                } else {
                    path.starts_with(&way)
                }
        })
    }
}

fn outcome_place<'t>(
    model: &Modelled,
    after: TermRef<'t>,
) -> Option<(PlaceRef<'t>, Option<fair_names::symbols::FnId>, TyId)> {
    if let Some((place, asked)) = after.place_after() {
        return Some((place, None, asked));
    }
    let mut inner = after;
    while let Form::Narrowed(next) | Form::Op(Operation::Coerce(_, next)) = inner.form() {
        inner = next;
    }
    if let Form::Call(Callee::Fn(of), _, args) = inner.form()
        && model.reads_held(of)
        && let Some((place, _)) = args.into_iter().find_map(TermRef::place_after)
    {
        return Some((place, Some(of), after.ty()));
    }
    None
}

/// Each place that `t`, a rule's `then`, states an outcome for (`:=` or `:∈`), with its type
/// and what it becomes where the whole place is stated.
fn stated_after<'t>(model: &Modelled, t: TermRef<'t>) -> Vec<StatedAfter<'t>> {
    let mut stated = Vec::new();
    let mut open = vec![t];
    while let Some(next) = open.pop() {
        if let Some((after, becomes)) = next.outcome() {
            if let Some((place, read, asked)) = outcome_place(model, after) {
                stated.push((place, read, asked, Some(becomes)));
            } else {
                for one in after.descendants() {
                    if let Some((place, asked)) = one.place_after() {
                        stated.push((place, None, asked, None));
                    }
                }
            }
        } else {
            match next.form() {
                Form::Narrowed(inner) => open.push(inner),
                Form::Op(Operation::Logic(Logic::And, [a, b])) => open.extend([a, b]),
                Form::Op(Operation::Logic(Logic::Implies, [_, b])) => open.push(b),
                Form::Match(_, arms) => open.extend(arms.iter().map(|arm| arm.value)),
                _ => {}
            }
        }
    }
    stated
}

/// A place read after the step, with its optional `reads_held` part, its type,
/// and what it is said to become.
type StatedAfter<'t> = (
    PlaceRef<'t>,
    Option<fair_names::symbols::FnId>,
    TyId,
    Option<Becomes<'t>>,
);

/// Whether `value`, a term of the rule `contract` on a call, reads nothing the
/// call leaves or gives: what it does read is of its type before the call.
fn is_of_before(contract: Contract<'_>, value: TermRef<'_>) -> bool {
    let given = contract
        .result()
        .into_iter()
        .chain(contract.answering().answer);
    let given: Vec<_> = given.collect();
    let reads_given = |term: TermRef<'_>| given.iter().any(|one| term.is_read_of(*one));
    value.reads_one_state() && !value.descendants().into_iter().any(reads_given)
}
