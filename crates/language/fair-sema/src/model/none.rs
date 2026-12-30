//! Which type parameters tell `none` apart, and which are given a type it is a value of.
//!
//! A type parameter is read as a type whose values are all something. What is shown of
//! one that is only passed on and compared holds of an optional too. It may be false
//! there of one whose values are read as values of `T?`, which of an optional is that same
//! optional, or are tested for `none`. Where some call gives such a one an optional, what the
//! texts that read it owe is asked again with an optional in its place.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::symbols::{Generic, Group as _, InterfaceId, ProvisionId, Symbols, TypeParamId};
use fair_terms::{Form, Terms, TypeArg};
use fair_types::kind::{TyForm, TyId, Types, kinds};

use super::Modelled;

/// What std and a design say of `none` and their type parameters.
#[derive(Debug)]
pub(super) struct NoneTold {
    /// Each type parameter that tells `none` apart.
    apart: BTreeSet<TypeParamId>,
    /// Each of those that is somewhere given a type `none` is a value of, with the optional of
    /// any one type.
    optional: Vec<(TypeParamId, TyId)>,
    /// Each interface that a type provides with a type parameter that the interface's own do
    /// not say, that tells `none` apart and that is somewhere given a type `none` is a value
    /// of, with that parameter.
    unkept: BTreeMap<InterfaceId, TypeParamId>,
}

impl NoneTold {
    pub(super) fn of(model: &Modelled) -> NoneTold {
        let signed = model.signed();
        let mut reading = Reading {
            types: signed.types(),
            symbols: signed.names().symbols(),
            apart: BTreeSet::new(),
            given_none: BTreeSet::new(),
            given: Vec::new(),
        };
        for ty in reading.types.every() {
            reading.of_type(ty, model);
        }
        for terms in model.bodies().every_terms() {
            reading.of_body(terms);
        }
        let mut hidden = Vec::new();
        for provision in reading.symbols.every_id().filter_map(ProvisionId::of) {
            if let Ok(sig) = signed.sigs().of(provision) {
                hidden.extend(reading.of_provision(sig.provider, sig.interface));
            }
        }
        let back = reading.given.iter().map(|(arg, param)| (*param, *arg));
        let apart = reached(&reading.apart, back.collect());
        let given_none = reached(&reading.given_none, reading.given.clone());
        let optional: BTreeMap<_, _> = (apart.intersection(&given_none))
            .map(|param| (*param, reading.types.any_or_none(*param)))
            .collect();
        hidden.retain(|(_, param)| optional.contains_key(param));
        let unkept = hidden.into_iter().collect();
        let optional = optional.into_iter().collect();
        NoneTold {
            apart,
            optional,
            unkept,
        }
    }

    /// Each type parameter that tells `none` apart and is somewhere given a type it is a value
    /// of, with the optional of any one type.
    pub(super) fn optional(&self) -> &[(TypeParamId, TyId)] {
        &self.optional
    }

    /// Whether `terms` reads one of those, so that some call reads it at an optional.
    pub(super) fn is_read_at_optional(&self, terms: &Terms, types: &Types) -> bool {
        let read = terms.types_read().flat_map(|ty| types.ty(ty).params());
        let optional = |param| self.optional.iter().any(|(one, _)| *one == param);
        !self.optional.is_empty() && read.into_iter().any(optional)
    }

    /// Whether `param` tells `none` apart.
    pub(super) fn tells(&self, param: TypeParamId) -> bool {
        self.apart.contains(&param)
    }

    /// The type parameter by which a type may not keep what `interface` promises, whatever
    /// a call gives the interface's own.
    pub(super) fn unkept(&self, interface: InterfaceId) -> Option<TypeParamId> {
        self.unkept.get(&interface).copied()
    }
}

/// `from`, with each parameter that `leads`, pairs of one and the next, lead to from there.
fn reached(
    from: &BTreeSet<TypeParamId>,
    leads: Vec<(TypeParamId, TypeParamId)>,
) -> BTreeSet<TypeParamId> {
    let mut after: BTreeMap<TypeParamId, Vec<TypeParamId>> = BTreeMap::new();
    for (one, next) in leads {
        after.entry(one).or_default().push(next);
    }
    let mut found = BTreeSet::new();
    let mut open: Vec<TypeParamId> = from.iter().copied().collect();
    while let Some(param) = open.pop() {
        if found.insert(param) {
            open.extend(after.remove(&param).into_iter().flatten());
        }
    }
    found
}

/// What is found so far of the type parameters of std and a design.
struct Reading<'m> {
    types: &'m Types,
    symbols: &'m Symbols,
    apart: BTreeSet<TypeParamId>,
    given_none: BTreeSet<TypeParamId>,
    /// Each type parameter that is given for another, alone or as an arm, before that other:
    /// what tells the values of the other apart tells its own apart too.
    given: Vec<(TypeParamId, TypeParamId)>,
}

impl Reading<'_> {
    /// The type parameter `ty` is under its refinements.
    fn param(&self, ty: TyId) -> Option<TypeParamId> {
        match self.types.kind(self.types.unrefined(ty)) {
            TyForm::Param(kinds::Param::Read(param)) => Some(*param),
            _ => None,
        }
    }

    /// Takes in that `args` are given for the type parameters of `of`.
    fn give(&mut self, of: Generic, args: impl IntoIterator<Item = Option<TyId>>) {
        for (param, arg) in self.symbols.type_params_of(of).into_iter().zip(args) {
            let Some(arg) = arg else {
                continue;
            };
            for arm in self.types.ty(arg).arms_of() {
                self.given
                    .extend(self.param(arm.id()).map(|arm| (arm, param)));
            }
            if self.types.ty(arg).may_be_none() {
                self.given_none.insert(param);
            }
        }
    }

    /// Takes in that `provider` provides `interface`: a call through the interface gives the
    /// provider's type parameters what it gives the interface's own that stand for them.
    /// Gives each interface with each type parameter of the provider that none of its own
    /// stands for.
    fn of_provision(&mut self, provider: TyId, interface: TyId) -> Vec<(InterfaceId, TypeParamId)> {
        let mut hidden = Vec::new();
        let TyForm::Met(kinds::Met(met)) = self.types.kind(interface) else {
            return hidden;
        };
        for (of, args) in met {
            let mut left = BTreeSet::from_iter(self.types.ty(provider).params());
            let own = self.symbols.type_params_of(Generic::Interface(*of));
            for (own, arg) in own.into_iter().zip(args) {
                if let Some(param) = self.param(*arg) {
                    self.given.push((own, param));
                    left.remove(&param);
                }
            }
            hidden.extend(left.into_iter().map(|param| (*of, param)));
        }
        hidden
    }

    fn of_type(&mut self, ty: TyId, model: &Modelled) {
        let each = |args: &[TyId]| -> Vec<_> { args.iter().copied().map(Some).collect() };
        match self.types.kind(ty) {
            // `none`, or a value of another arm, may be one of the parameter's own values.
            TyForm::Optional(_) | TyForm::Sum(_) => {
                let arms = self.types.ty(ty).arms_of();
                let params: Vec<_> = arms.iter().filter_map(|arm| self.param(arm.id())).collect();
                self.apart.extend(params);
            }
            TyForm::Record(kinds::RecordOf { of, args }) => {
                self.give(Generic::Record(*of), each(args));
            }
            TyForm::Enum(kinds::Enum { of, args, .. }) => {
                self.give(Generic::Enum(*of), each(args));
            }
            TyForm::Met(kinds::Met(met)) => {
                for (of, args) in met {
                    self.give(Generic::Interface(*of), each(args));
                }
            }
            // The condition is read once, over the type parameters of the line it is on.
            TyForm::Refined(kinds::Refined { of, by }) => {
                let stated = model.signed().shapes().refine_owner(*by);
                let over = Generic::of(stated).map(|of| self.symbols.type_params_of(of));
                for within in self.types.ty(*of).params() {
                    let over = over.iter().flatten();
                    self.given.extend(over.map(|param| (within, *param)));
                }
            }
            _ => {}
        }
    }

    fn of_body(&mut self, terms: &Terms) {
        for call in terms.calls() {
            if let Form::Call(callee, types, _) = call.term.form()
                && let Some(of) = callee.generic(self.symbols)
            {
                self.give(of, types.iter().map(TypeArg::ty));
            }
        }
        // A pattern does not say what type it tests, so each the body reads may be the one.
        if terms.tests_none() {
            let read = terms.types_read().map(|ty| self.types.ty(ty).params());
            self.apart.extend(read.flatten());
        }
    }
}
