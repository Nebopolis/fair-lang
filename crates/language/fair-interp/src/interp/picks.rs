//! The members of a known collection that each value of one field picks.
//! A binder reads them in place of every member where a conjunct `v.f = e`
//! is false of each other member: the members whose field holds `e`'s
//! value, and in a join `a.x = b.y`, those whose `y` holds the `x` of the
//! member `a` stands for. A field `via unique` picks one member at each
//! value, which the solver states as `CallingOf::Picked`.

use std::collections::HashMap;
use std::sync::Arc;

use fair_names::symbols::FieldId;
use fair_types::kind::TyId;
use fair_value::{EvalValue, Value};

/// What picks are made of: a collection's members, each read as a value
/// of `member`, and the field `field` read of each at the type `holder`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) struct PicksOf {
    pub(super) members: Arc<[Value]>,
    pub(super) member: TyId,
    pub(super) holder: TyId,
    pub(super) field: FieldId,
}

/// The members of one collection by their value of one field, each by its
/// place among them. A member whose value does not compute, or holds a
/// template with a hole, is among the members of every value, since an
/// equality with it may be no falsehood.
#[derive(Debug)]
pub(crate) struct Picks {
    values: Box<[Option<EvalValue>]>,
    by: HashMap<EvalValue, Vec<usize>>,
    rest: Vec<usize>,
}

impl Picks {
    /// The picks of the members whose values of the field are `values`,
    /// in order: none for a member whose equality may not settle.
    pub(super) fn of(values: Vec<Option<EvalValue>>) -> Picks {
        let mut by: HashMap<EvalValue, Vec<usize>> = HashMap::new();
        let mut rest = Vec::new();
        for (place, value) in values.iter().enumerate() {
            match value {
                Some(value) => by.entry(value.clone()).or_default().push(place),
                None => rest.push(place),
            }
        }
        Picks {
            values: values.into_boxed_slice(),
            by,
            rest,
        }
    }

    /// The reads its making takes: one per member.
    pub(super) fn reads(&self) -> usize {
        self.values.len()
    }

    /// The value of the member at `place`, where an equality with it settles.
    pub(super) fn value(&self, place: usize) -> Option<&EvalValue> {
        self.values.get(place)?.as_ref()
    }

    /// The places of the members whose value may be `value`, in order.
    pub(super) fn members(&self, value: &EvalValue) -> Vec<usize> {
        let held = self.by.get(value).map_or(&[][..], Vec::as_slice);
        if self.rest.is_empty() {
            return held.to_vec();
        }
        let mut all: Vec<usize> = held.iter().chain(&self.rest).copied().collect();
        all.sort_unstable();
        all
    }
}
