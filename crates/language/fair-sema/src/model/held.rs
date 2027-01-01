//! Held records, `reads_held` functions, and canonical identities for declared
//! held values sharing one static key path.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::layout::LaidOut;
use fair_names::symbols::{
    FieldId, FnId, Generic, Group as _, Holder, RecordId, Sym, TypeParamId, ValueId,
};
use fair_syntax::NodeRef;
use fair_terms::{Atom, Constructed, FieldSource, Form, Operation, TermRef};
use fair_types::kind::{TyForm, TyId};
use fair_value::{EvalValue, Interim, Value};

use crate::elaborated::HasTerms;
use crate::form::Valued;

use super::applied::Applied;
use super::effects::Effects;
use super::place::{Place, Root};

/// Declarations in `layer` carrying `mark`, filtered through `cast`.
pub(super) fn marked_decls<L: HasTerms + ?Sized, Id: Ord>(
    layer: &L,
    applied: &Applied,
    mark: Option<RecordId>,
    cast: impl Fn(Sym) -> Option<Id>,
) -> BTreeSet<Id> {
    let Some(mark) = mark else {
        return BTreeSet::new();
    };
    layer
        .signed()
        .names()
        .symbols()
        .ids()
        .filter(|&sym| applied.carries(Holder::Decl(sym), mark))
        .filter_map(cast)
        .collect()
}

impl Effects {
    /// Whether `of` carries `std.core.reads_held`.
    #[must_use]
    pub(crate) fn reads_held(&self, of: FnId) -> bool {
        self.0.layers().any(|l| l.reads_held_fns.contains(&of))
    }

    /// Whether `of` carries `std.core.held`.
    #[must_use]
    pub(crate) fn is_held_record(&self, of: RecordId) -> bool {
        self.0.layers().any(|l| l.held_records.contains(&of))
    }

    /// Whether any arm of `ty` is laid out by a held record.
    #[must_use]
    pub(crate) fn is_held_ty<L: HasTerms + ?Sized>(&self, layer: &L, ty: TyId) -> bool {
        layer
            .signed()
            .types()
            .ty(ty)
            .arms_of()
            .into_iter()
            .any(|arm| arm.laid_out_by().is_some_and(|r| self.is_held_record(r)))
    }

    /// Whether the declared value `id` is laid out by a held record.
    #[must_use]
    pub(crate) fn is_held_value<L: HasTerms + ?Sized>(&self, layer: &L, id: ValueId) -> bool {
        let signed = layer.signed();
        signed
            .sigs()
            .value(id)
            .and_then(|ty| signed.types().ty(ty).laid_out_by())
            .is_some_and(|r| self.is_held_record(r))
    }

    /// Declared held values whose type fits a held arm of `ty`.
    pub(crate) fn held_things_of<'a, L: HasTerms + ?Sized>(
        &'a self,
        layer: &'a L,
        ty: TyId,
    ) -> impl Iterator<Item = ValueId> + 'a {
        let signed = layer.signed();
        signed
            .types()
            .ty(ty)
            .arms_of()
            .into_iter()
            .filter(|arm| arm.laid_out_by().is_some_and(|r| self.is_held_record(r)))
            .flat_map(|arm| signed.declared_of(arm.id()))
            .filter_map(ValueId::of)
    }

    /// Each `reads_held` function that takes a held arm of `ty` as a parameter.
    pub(crate) fn reads_held_for<L: HasTerms + ?Sized>(&self, layer: &L, ty: TyId) -> Vec<FnId> {
        let signed = layer.signed();
        let types = signed.types();
        let records: Vec<RecordId> = types
            .ty(ty)
            .arms_of()
            .into_iter()
            .filter_map(|arm| arm.laid_out_by().filter(|&r| self.is_held_record(r)))
            .collect();
        if records.is_empty() {
            return Vec::new();
        }
        self.0
            .layers()
            .flat_map(|l| l.reads_held_fns.iter().copied())
            .filter(|&fn_id| {
                signed.sigs().of(fn_id).ok().is_some_and(|sig| {
                    sig.params.iter().any(|&p| {
                        signed.sigs().of(p).ok().is_some_and(|&pty| {
                            types
                                .ty(pty)
                                .arms_of()
                                .into_iter()
                                .any(|arm| arm.laid_out_by().is_some_and(|r| records.contains(&r)))
                        })
                    })
                })
            })
            .collect()
    }

    /// Result type of `reads_held` function `fn_id` applied to a held value of `holder_ty`.
    pub(crate) fn reads_held_result<L: HasTerms + ?Sized>(
        &self,
        layer: &L,
        fn_id: FnId,
        holder_ty: TyId,
    ) -> Option<TyId> {
        let signed = layer.signed();
        let sig = signed.sigs().of(fn_id).ok()?;
        let result = sig.result?;
        let types = signed.types();
        if !types.ty(result).reads_param() {
            return Some(result);
        }
        let (holder_rec, holder_args) = types.ty(holder_ty).laid_out_at()?;
        if !self.is_held_record(holder_rec) {
            return None;
        }
        let fn_params = signed.names().symbols().type_params_of(Generic::Fn(fn_id));
        let mut params: Vec<TypeParamId> = Vec::new();
        let mut args: Vec<TyId> = Vec::new();
        for &param in &sig.params {
            let Ok(&pty) = signed.sigs().of(param) else {
                continue;
            };
            for arm in types.ty(pty).arms_of() {
                if let Some((rec, arm_args)) = arm.laid_out_at()
                    && rec == holder_rec
                {
                    for (&arm_arg, &actual) in arm_args.iter().zip(holder_args) {
                        if let TyForm::Param(tp) = types.kind(arm_arg)
                            && let Some(id) = tp.of()
                            && fn_params.contains(&id)
                        {
                            params.push(id);
                            args.push(actual);
                        }
                    }
                }
            }
        }
        Some(types.filled(result, &params, &args))
    }

    /// Canonical `ValueId` for a declared held value sharing a static key path.
    #[must_use]
    pub(crate) fn canonical_held(&self, id: ValueId) -> ValueId {
        self.0
            .layers()
            .find_map(|l| l.canonical_held.get(&id).copied())
            .unwrap_or(id)
    }

    /// Replaces a store root in `place` with its canonical `ValueId`.
    #[must_use]
    pub(crate) fn canon_place(&self, place: Place) -> Place {
        match place.root().store() {
            Some(id) => {
                let canon = self.canonical_held(id);
                if canon == id {
                    place
                } else {
                    Place::at(Root::of_store(canon), place.path())
                }
            }
            None => place,
        }
    }

    /// Groups of declared held values sharing one static key path, with that path.
    pub(crate) fn shared_held_paths(&self) -> impl Iterator<Item = (&str, &[ValueId])> + '_ {
        self.0
            .layers()
            .flat_map(|l| l.shared_held_paths.iter())
            .map(|(path, ids)| (path.as_str(), ids.as_slice()))
    }

    /// Maps each declared held value whose concrete `held_key`/`held_parent` path is
    /// statically known and shared with another to the least `ValueId` with that path,
    /// and collects each shared `(path, ids)` group.
    pub(super) fn canonical_held_map<L: HasTerms + ?Sized>(
        &self,
        layer: &L,
        applied: &Applied,
    ) -> (BTreeMap<ValueId, ValueId>, Vec<(String, Vec<ValueId>)>) {
        let Some(key_mark) = layer.vocab().held_key else {
            return (BTreeMap::new(), Vec::new());
        };
        let parent_mark = layer.vocab().held_parent;
        let signed = layer.signed();
        let mut steps: BTreeMap<ValueId, (String, Option<ValueId>, NodeRef)> = BTreeMap::new();
        for value in signed.names().symbols().design_ids().filter_map(ValueId::of) {
            let Some(record) = signed
                .sigs()
                .value(value)
                .and_then(|ty| signed.types().ty(ty).laid_out_by())
                .filter(|&r| self.is_held_record(r))
            else {
                continue;
            };
            if let Some((kf, pf)) = key_fields(layer, applied, record, key_mark, parent_mark)
                && let Some(step) = read_step(layer, value, record, kf, pf)
            {
                steps.insert(value, step);
            }
        }
        let mut by_path: BTreeMap<String, Vec<ValueId>> = BTreeMap::new();
        for &value in steps.keys() {
            if let Some(full) = join_path(value, &steps) {
                by_path.entry(full).or_default().push(value);
            }
        }
        let mut aliases = BTreeMap::new();
        let mut shared = Vec::new();
        for (path, mut ids) in by_path {
            if ids.len() < 2 {
                continue;
            }
            ids.sort_unstable();
            let canon = ids[0];
            for &id in ids.iter().skip(1) {
                aliases.insert(id, canon);
            }
            shared.push((path, ids));
        }
        (aliases, shared)
    }
}

fn key_fields<L: HasTerms + ?Sized>(
    layer: &L,
    applied: &Applied,
    record: RecordId,
    key_mark: RecordId,
    parent_mark: Option<RecordId>,
) -> Option<(FieldId, Option<FieldId>)> {
    let layout = LaidOut::found(layer.signed().names().layouts(), record)?
        .as_ref()
        .ok()?;
    let (mut key, mut parent) = (None, None);
    for m in layout.members() {
        let holder = Holder::Decl(m.member.symbol());
        if applied.carries(holder, key_mark) {
            key = Some(m.member);
        }
        if parent_mark.is_some_and(|mark| applied.carries(holder, mark)) {
            parent = Some(m.member);
        }
    }
    Some((key?, parent))
}

fn peel<'l>(mut term: TermRef<'l>) -> TermRef<'l> {
    while let Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) = term.form() {
        term = inner;
    }
    term
}

fn field_term<'l, L: HasTerms + ?Sized>(
    layer: &'l L,
    value: ValueId,
    record: RecordId,
    mut field: FieldId,
) -> Option<TermRef<'l>> {
    let bodies = layer.bodies();
    let mut seen = BTreeSet::from([value]);
    let mut term = bodies.open(Valued::Line(value)).ok()??.root();
    loop {
        match peel(term).form() {
            Form::Op(Operation::Make {
                of: Constructed::Record(made),
                spreads,
                fields,
            }) if made == record => match fields.iter().find(|(f, _)| *f == field).map(|(_, s)| *s)
            {
                Some(FieldSource::Given { term, .. }) => return Some(term),
                None | Some(FieldSource::Default) => {
                    return Some(bodies.open(Valued::Default(field)).ok()??.root());
                }
                Some(FieldSource::Spread { spread, field: f }) => {
                    term = *spreads.get(spread)?;
                    field = f;
                }
                Some(FieldSource::Inherited(_)) => return None,
            },
            Form::Atom(Atom::Value(other)) if seen.insert(other) => {
                term = bodies.open(Valued::Line(other)).ok()??.root();
            }
            _ => return None,
        }
    }
}

fn read_step<L: HasTerms + ?Sized>(
    layer: &L,
    value: ValueId,
    record: RecordId,
    key_field: FieldId,
    parent_field: Option<FieldId>,
) -> Option<(String, Option<ValueId>, NodeRef)> {
    let signed = layer.signed();
    let names = signed.names();
    let mut key_term = peel(field_term(layer, value, record, key_field)?);
    let mut seen = BTreeSet::new();
    while let Form::Atom(Atom::Const(c)) = key_term.form() {
        if !seen.insert(c) {
            return None;
        }
        key_term = peel(layer.bodies().open(Valued::Const(c)).ok()??.root());
    }
    let at = key_term.at();
    let EvalValue::Text(key) = key_term.written(names, signed)?.into_whole().ok()?.leave().ok()?
    else {
        return None;
    };
    let parent = match parent_field {
        None => None,
        Some(pf) => match peel(field_term(layer, value, record, pf)?).form() {
            Form::Atom(Atom::Value(id)) => Some(id),
            _ => match peel(field_term(layer, value, record, pf)?).written(names, signed)? {
                Interim::Whole(Value::None) => None,
                Interim::Whole(Value::Node(Holder::Decl(sym))) => Some(ValueId::of(sym)?),
                _ => return None,
            },
        },
    };
    Some((key.to_string(), parent, at))
}

fn join_path(
    start: ValueId,
    steps: &BTreeMap<ValueId, (String, Option<ValueId>, NodeRef)>,
) -> Option<String> {
    let (mut parts, mut cur, mut seen) = (Vec::new(), start, BTreeSet::new());
    while seen.insert(cur) {
        let (step, parent, at) = steps.get(&cur)?;
        parts.push((step.as_str(), *at));
        match parent {
            Some(next) => cur = *next,
            None => {
                let mut whole = EvalValue::Text(Box::from(""));
                for (part, at) in parts.iter().rev() {
                    whole = whole.join_path(&EvalValue::Text(Box::from(*part)), *at).ok()?;
                }
                return match whole {
                    EvalValue::Text(text) => Some(text.to_string()),
                    _ => None,
                };
            }
        }
    }
    None
}
