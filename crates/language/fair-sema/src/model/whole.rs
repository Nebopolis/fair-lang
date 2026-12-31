//! What the type of a place asks of a value that a call writes there whole,
//! where the value's own type asks it too: every value of a type is within
//! it, so the step is not asked it again.

use std::collections::BTreeSet;

use fair_terms::TermRef;

use super::Modelled;
use super::effects::Site;
use super::handles::{AskedAt, asked_at};
use super::place::{Place, Reach};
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

    fn left_by(&self, contract: Contract<'_>, site: &Site, left: &mut BTreeSet<AskedAt>) {
        let sides = contract.then().conjuncts().into_iter();
        for (one, other) in sides.filter_map(TermRef::equated) {
            for (after, value) in [(one, other), (other, one)] {
                let Some((place, asked)) = after.place_after() else {
                    continue;
                };
                if !is_of_before(contract, value) || !self.signed().fits(value.own_ty(), asked) {
                    continue;
                }
                let place = Place::of(&place, &Place::doer());
                let place = Reach::of_places(place.into_iter().collect());
                for place in site.carry(&place, true).places().into_iter().flatten() {
                    let asks = self.signed().asks(asked);
                    left.extend(asks.iter().map(|ask| asked_at(place, ask)));
                }
            }
        }
    }
}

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
