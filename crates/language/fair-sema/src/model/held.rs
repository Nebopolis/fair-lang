//! Held records and `reads_held` functions of a layer and of std's under it.

use std::collections::BTreeSet;

use fair_core_ids::{Layered, NoIds};
use fair_lang_base::{Diagnosed, Diags};
use fair_lang_derive::Layers;
use fair_names::symbols::{FnId, Generic, Group as _, Holder, RecordId, Sym, TypeParamId, ValueId};
use fair_terms::CallRef;
use fair_types::kind::{Ty, TyForm, TyId};

use crate::elaborated::HasTerms;

use super::StageGround;
use super::applied::Applied;

/// Held records and `reads_held` functions of a layer and of std's under it.
#[derive(Debug, Default, Layers)]
pub(crate) struct Held(Layered<HeldTable>);

#[derive(Debug, Default)]
pub(crate) struct HeldTable {
    records: BTreeSet<RecordId>,
    reads_fns: BTreeSet<FnId>,
}

impl NoIds for HeldTable {}

impl Diagnosed for Held {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl Held {
    /// Collects held records and `reads_held` functions of `layer` on top of `base`.
    pub(crate) fn of<L: HasTerms>(layer: &L, applied: &Applied, base: &StageGround) -> Self {
        let mut held = Held::start(base, |std| &std.model().held);
        let vocab = layer.vocab();
        let own = held.0.own_mut();
        own.records = marked_decls(layer, applied, vocab.held, RecordId::of);
        own.reads_fns = marked_decls(layer, applied, vocab.reads_held, FnId::of)
            .into_iter()
            .filter(|&fn_id| {
                layer
                    .signed()
                    .sigs()
                    .of(fn_id)
                    .is_ok_and(|sig| sig.params.len() == 1)
            })
            .collect();
        held
    }

    /// Whether `of` carries `std.core.reads_held`.
    #[must_use]
    pub(crate) fn reads_held(&self, of: FnId) -> bool {
        self.0.layers().any(|l| l.reads_fns.contains(&of))
    }

    /// Whether `of` carries `std.core.held_state`.
    #[must_use]
    pub(crate) fn is_held_record(&self, of: RecordId) -> bool {
        self.0.layers().any(|l| l.records.contains(&of))
    }

    /// Each arm of `ty` laid out by a held record, paired with that record.
    fn held_arms<'a, L: HasTerms + ?Sized>(
        &'a self,
        layer: &'a L,
        ty: TyId,
    ) -> impl Iterator<Item = (Ty<'a>, RecordId)> + 'a {
        layer
            .signed()
            .types()
            .ty(ty)
            .arms_of()
            .into_iter()
            .filter_map(|arm| {
                arm.laid_out_by()
                    .filter(|&r| self.is_held_record(r))
                    .map(|r| (arm, r))
            })
    }

    /// Whether any arm of `ty` is laid out by a held record.
    #[must_use]
    pub(crate) fn is_held_ty<L: HasTerms + ?Sized>(&self, layer: &L, ty: TyId) -> bool {
        self.held_arms(layer, ty).next().is_some()
    }

    /// Whether the declared value `id` is laid out by a held record.
    #[must_use]
    pub(crate) fn is_held_value<L: HasTerms + ?Sized>(&self, layer: &L, id: ValueId) -> bool {
        layer
            .signed()
            .sigs()
            .value(id)
            .is_some_and(|ty| self.is_held_ty(layer, ty))
    }

    /// The type of the thing whose state `call` reads, none where it reads none: what its
    /// argument is before it is read at the parameter's type, so a path given to a function
    /// that also takes a held record is no held thing.
    pub(crate) fn held_read<L: HasTerms + ?Sized>(
        &self,
        layer: &L,
        call: CallRef<'_>,
    ) -> Option<TyId> {
        call.callee.fn_id().filter(|&of| self.reads_held(of))?;
        call.args()
            .map(|arg| arg.same_value().ty())
            .find(|&ty| self.is_held_ty(layer, ty))
    }

    /// Declared held values whose type fits a held arm of `ty`.
    pub(crate) fn held_things_of<'a, L: HasTerms + ?Sized>(
        &'a self,
        layer: &'a L,
        ty: TyId,
    ) -> impl Iterator<Item = ValueId> + 'a {
        let signed = layer.signed();
        self.held_arms(layer, ty)
            .flat_map(|(arm, _)| signed.declared_of(arm.id()))
            .filter_map(ValueId::of)
    }

    /// Each `reads_held` function that takes a held arm of `ty` as a parameter.
    pub(crate) fn reads_held_for<L: HasTerms + ?Sized>(&self, layer: &L, ty: TyId) -> Vec<FnId> {
        let signed = layer.signed();
        let records: Vec<RecordId> = self.held_arms(layer, ty).map(|(_, r)| r).collect();
        if records.is_empty() {
            return Vec::new();
        }
        self.0
            .layers()
            .flat_map(|l| l.reads_fns.iter().copied())
            .filter(|&fn_id| {
                signed.sigs().of(fn_id).is_ok_and(|sig| {
                    sig.params.iter().any(|&p| {
                        signed.sigs().of(p).is_ok_and(|&pty| {
                            self.held_arms(layer, pty)
                                .any(|(_, r)| records.contains(&r))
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
            for (arm, rec) in self.held_arms(layer, pty) {
                if rec == holder_rec
                    && let Some((_, arm_args)) = arm.laid_out_at()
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
}

fn marked_decls<L: HasTerms + ?Sized, Id: Ord>(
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
