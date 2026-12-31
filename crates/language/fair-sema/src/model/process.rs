//! What the process of a machine holds, and what a start of it sets: every
//! place of its component that no `store.kept` carries from one run of the
//! process to the next.

use fair_lang_base::Diagnosed;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{Group as _, Holder, MachineId, Sym, VarId};
use fair_types::kind::TyId;

use super::applied::Applied;
use super::flow;
use super::machine::{Home, runs_for_each};
use super::place::{Place, Reach, Root};
use crate::elaborated::HasTerms;

/// The places of a machine's process: those of its component's or its
/// folder's vars, and the instance the machine runs over.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Process {
    /// Each place it holds.
    pub(crate) holds: Reach,
    /// Those a start of it sets, to a value the design does not say.
    pub(crate) starts: Reach,
}

impl Process {
    /// The process of `machine`, whose state is at `state`.
    pub(super) fn of<L: HasTerms + ?Sized>(
        layer: &L,
        attrs: &Applied,
        machine: MachineId,
        state: &Place,
    ) -> Process {
        let symbols = layer.signed().names().symbols();
        let sigs = layer.signed().sigs();
        let home = flow::home(layer, machine);
        let mut process = Process {
            holds: Reach::NOTHING,
            starts: Reach::NOTHING,
        };
        let kept = Kept { layer, attrs };
        let mut hold = |place: Place, ty: Option<TyId>| {
            if !kept.is_kept(&place) {
                kept.unkept(place.clone(), ty, &mut process.starts);
            }
            process.holds.add(place);
        };
        for var in symbols.ids().filter_map(VarId::of) {
            let is_here = match home {
                Home::Component(of) => symbols.component_of(var) == Some(of),
                Home::Folder(of) => {
                    symbols.component_of(var).is_none() && symbols.module_of(var) == of
                }
            };
            if is_here {
                let ty = sigs.of(var).ok().copied();
                hold(Place::at(Root::of(StatePlace::Var(var)), &[]), ty);
            }
        }
        let instance = Place::instance(layer, machine);
        let ty = sigs.of(machine).ok().and_then(|sig| sig.instance);
        hold(instance, ty);
        // Each machine of the process starts in its initial state, kept or not.
        let beside = (symbols.ids().filter_map(MachineId::of))
            .filter(|other| *other != machine && flow::home(layer, *other) == home)
            .filter_map(|other| {
                let line = sigs.of(other).ok()?.line.as_ref().ok()?;
                Some(Place::at(Root::of(line.root?), &line.fields))
            });
        let members = (symbols.ids().filter_map(MachineId::of))
            .filter(|other| flow::home(layer, *other) == home)
            .filter_map(|other| runs_for_each(layer, other));
        for place in beside.chain(members).chain([state.clone()]) {
            process.starts.add(place.clone());
            process.holds.add(place);
        }
        process
    }
}

/// Which places carry `store.kept`.
struct Kept<'a, L: ?Sized> {
    layer: &'a L,
    attrs: &'a Applied,
}

impl<L: HasTerms + ?Sized> Kept<'_, L> {
    /// Whether the declaration `of` carries it.
    fn carries(&self, of: Sym) -> bool {
        let kept = self.layer.vocab().kept;
        kept.is_some_and(|kept| self.attrs.carries(Holder::Decl(of), kept))
    }

    /// Whether `place` stands in one that carries it, or does itself.
    fn is_kept(&self, place: &Place) -> bool {
        let var = match place.root().state_place() {
            Some(StatePlace::Var(var)) => Some(var.symbol()),
            _ => None,
        };
        let fields = place.path().iter().map(|field| field.symbol());
        var.into_iter().chain(fields).any(|of| self.carries(of))
    }

    /// Adds to `out` what a start sets of `place`, of the type `ty`: each part of it
    /// that is not kept, which is the whole of it where none is. Whether one is.
    fn unkept(&self, place: Place, ty: Option<TyId>, out: &mut Reach) -> bool {
        let signed = self.layer.signed();
        let record = ty.and_then(|ty| signed.types().ty(ty).laid_out_by());
        let fields = record.and_then(|record| signed.fields(record)?.ok());
        let mut set = Reach::NOTHING;
        let mut keeps = false;
        for (field, ty) in fields.into_iter().flatten() {
            let at = place.under(&[field]);
            // A record that holds itself is an error of its own.
            if at == place {
                continue;
            }
            keeps |= self.carries(field.symbol()) || self.unkept(at, Some(ty), &mut set);
        }
        if keeps {
            out.join(set);
        } else {
            out.add(place);
        }
        keeps
    }
}
