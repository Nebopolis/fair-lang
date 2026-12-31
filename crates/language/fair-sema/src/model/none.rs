//! Which type parameters tell `none` apart, and which of them one call gives an optional.
//!
//! A type parameter is read as a type whose values are all something. What is shown of
//! one that is only passed on and compared holds of an optional too. It may be false
//! there of one whose values are read as values of `T?`, which of an optional is that same
//! optional, or are tested for `none`. Where some call gives such ones an optional, what the
//! texts that read them owe is asked again with an optional in the place of each that the one
//! call gives one.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::symbols::{
    Generic, Group as _, InterfaceId, ProvisionId, Sym, Symbols, TypeParamId,
};
use fair_terms::{Form, Terms};
use fair_types::kind::{TyForm, TyId, Types, kinds};

use super::Modelled;

/// What std and a design say of `none` and their type parameters.
#[derive(Debug)]
pub(super) struct NoneTold {
    /// Each type parameter that tells `none` apart.
    apart: BTreeSet<TypeParamId>,
    /// By declaration, those of its type parameters that tell `none` apart and that one call or
    /// type gives a type `none` is a value of, with the optional of any one type beside each:
    /// one run for each such set.
    optional: BTreeMap<Sym, Vec<Vec<(TypeParamId, TyId)>>>,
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
        let apart = reading.told_apart();
        let together = reading.together(&apart);
        let given_none: BTreeSet<_> = together.values().flatten().flatten().collect();
        hidden.retain(|(_, param)| given_none.contains(param));
        let stands = |param: &TypeParamId| (*param, reading.types.own_or_none(*param));
        let runs = |sets: &BTreeSet<BTreeSet<_>>| {
            let runs = sets.iter().map(|set| set.iter().map(stands).collect());
            runs.collect()
        };
        NoneTold {
            optional: together
                .iter()
                .map(|(of, sets)| (*of, runs(sets)))
                .collect(),
            unkept: hidden.into_iter().collect(),
            apart,
        }
    }

    /// Those type parameters of `of` that tell `none` apart and that one call or type gives a
    /// type it is a value of, with the optional of any one type beside each: one run for each
    /// such set.
    pub(super) fn optional(&self, of: Generic, symbols: &Symbols) -> &[Vec<(TypeParamId, TyId)>] {
        let of = declaring(symbols, Some(of), symbols.type_params_of(of));
        let runs = of.and_then(|of| self.optional.get(&of));
        runs.map_or(&[], Vec::as_slice)
    }

    /// The runs of [`Self::optional`] at which some call reads `terms`. One is left out where
    /// another gives an optional to each that `terms` read of it, since what holds there of
    /// any value holds of each that is something.
    pub(super) fn read_at_optional(
        &self,
        terms: &Terms,
        (types, symbols): (&Types, &Symbols),
    ) -> Vec<&[(TypeParamId, TyId)]> {
        if self.optional.is_empty() {
            return Vec::new();
        }
        let read = terms.types_read().flat_map(|ty| types.ty(ty).params());
        let read = BTreeSet::from_iter(read);
        let of = declaring(symbols, Generic::of(terms.owner()), read.iter().copied());
        let mut most: Vec<(BTreeSet<TypeParamId>, &[_])> = Vec::new();
        for run in of
            .and_then(|of| self.optional.get(&of))
            .into_iter()
            .flatten()
        {
            let params = run.iter().map(|(param, _)| *param);
            let here: BTreeSet<_> = params.filter(|param| read.contains(param)).collect();
            if !here.is_empty() && !most.iter().any(|(more, _)| here.is_subset(more)) {
                most.retain(|(less, _)| !less.is_subset(&here));
                most.push((here, run));
            }
        }
        most.into_iter().map(|(_, run)| run).collect()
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

/// The declaration in whose text, `of` where that is known, `params` are read: the inherent op
/// where one is among them, as its text reads the type parameters of its type too.
fn declaring(
    symbols: &Symbols,
    of: Option<Generic>,
    params: impl IntoIterator<Item = TypeParamId>,
) -> Option<Sym> {
    let owners = params.into_iter().map(|param| symbols.owner(param));
    let each = of.into_iter().chain(owners);
    let of = each.max_by_key(|of| matches!(of, Generic::Method(_)));
    of.map(Generic::symbol)
}

/// The types that one call or type gives the type parameters of a declaration.
struct Given {
    /// The declaration in whose text it stands, by the type parameters that the types read.
    within: Option<Sym>,
    of: Sym,
    /// Each type parameter with the type given: with each that it may be, where a type does
    /// not say which.
    args: Vec<(TypeParamId, TyId)>,
}

/// What is found so far of the type parameters of std and a design.
struct Reading<'m> {
    types: &'m Types,
    symbols: &'m Symbols,
    apart: BTreeSet<TypeParamId>,
    given: Vec<Given>,
}

impl Reading<'_> {
    /// The type parameter `ty` is under its refinements.
    fn param(&self, ty: TyId) -> Option<TypeParamId> {
        match self.types.kind(self.types.unrefined(ty)) {
            TyForm::Param(kinds::Param { param, .. }) => Some(*param),
            _ => None,
        }
    }

    /// Each type parameter that `ty` is, alone or as an arm.
    fn arms(&self, ty: TyId) -> Vec<TypeParamId> {
        let arms = self.types.ty(ty).arms_of().into_iter();
        arms.filter_map(|arm| self.param(arm.id())).collect()
    }

    /// Takes in that the text of `within`, where that is known, gives `args` to type
    /// parameters of `of`.
    fn give(&mut self, within: Option<Generic>, of: Generic, args: Vec<(TypeParamId, TyId)>) {
        let read = args.iter().flat_map(|(_, ty)| self.types.ty(*ty).params());
        let within = declaring(self.symbols, within, read);
        let own = args.iter().map(|(param, _)| *param);
        if let Some(of) = declaring(self.symbols, Some(of), own) {
            self.given.push(Given { within, of, args });
        }
    }

    /// Takes in that a type gives `args` to the type parameters of `of`.
    fn give_all(&mut self, of: Generic, args: &[TyId]) {
        let own = self.symbols.type_params_of(of).into_iter();
        self.give(None, of, own.zip(args.iter().copied()).collect());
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
            let own = self.symbols.type_params_of(Generic::Interface(*of));
            let stands = own.into_iter().zip(args).filter_map(|(own, arg)| {
                let param = self.param(*arg)?;
                Some((param, self.types.own_param(own)))
            });
            let stands: Vec<_> = stands.collect();
            let mut left = BTreeSet::from_iter(self.types.ty(provider).params());
            left.retain(|param| stands.iter().all(|(told, _)| told != param));
            hidden.extend(left.into_iter().map(|param| (*of, param)));
            if let Some((param, _)) = stands.first() {
                let provider = self.symbols.owner(*param);
                self.give(Some(Generic::Interface(*of)), provider, stands);
            }
        }
        hidden
    }

    fn of_type(&mut self, ty: TyId, model: &Modelled) {
        match self.types.kind(ty) {
            // `none`, or a value of another arm, may be one of the parameter's own values.
            TyForm::Optional(_) | TyForm::Sum(_) => self.apart.extend(self.arms(ty)),
            TyForm::Record(kinds::RecordOf { of, args }) => {
                self.give_all(Generic::Record(*of), args);
            }
            TyForm::Enum(kinds::Enum { of, args, .. }) => self.give_all(Generic::Enum(*of), args),
            TyForm::Met(kinds::Met(met)) => {
                for (of, args) in met {
                    self.give_all(Generic::Interface(*of), args);
                }
            }
            // The condition is read once, over the type parameters of the line it is on.
            TyForm::Refined(kinds::Refined { of, by }) => {
                let shapes = model.signed().shapes();
                let written = shapes.refine_over(*by);
                if let Some(stated) = Generic::of(shapes.refine_owner(*by)) {
                    let mut args = self.types.stands_for(written, *of);
                    let mut left = self.types.ty(written).params();
                    left.retain(|param| args.iter().all(|(told, _)| told != param));
                    let parts = self.types.ty(*of).parts_within();
                    for param in left {
                        args.extend(parts.iter().map(|part| (param, *part)));
                    }
                    self.give(None, stated, args);
                }
            }
            _ => {}
        }
    }

    fn of_body(&mut self, terms: &Terms) {
        let within = Generic::of(terms.owner());
        for call in terms.calls() {
            if let Form::Call(callee, types, _) = call.term.form()
                && let Some(of) = callee.generic(self.symbols)
            {
                let own = self.symbols.type_params_of(of).into_iter();
                let args = own.zip(types.iter());
                let args = args.filter_map(|(param, given)| Some((param, given.ty()?)));
                self.give(within, of, args.collect());
            }
        }
        // A pattern does not say what type it tests, so each the body reads may be the one.
        if terms.tests_none() {
            let read = terms.types_read().map(|ty| self.types.ty(ty).params());
            self.apart.extend(read.flatten());
        }
    }

    /// Each type parameter that tells `none` apart: what tells the values of one apart tells
    /// those of each that is given for it, alone or as an arm.
    fn told_apart(&self) -> BTreeSet<TypeParamId> {
        let mut back: BTreeMap<TypeParamId, Vec<TypeParamId>> = BTreeMap::new();
        for (param, ty) in self.given.iter().flat_map(|given| &given.args) {
            back.entry(*param).or_default().extend(self.arms(*ty));
        }
        let mut found = BTreeSet::new();
        let mut open: Vec<TypeParamId> = self.apart.iter().copied().collect();
        while let Some(param) = open.pop() {
            if found.insert(param) {
                open.extend(back.remove(&param).into_iter().flatten());
            }
        }
        found
    }

    /// By declaration, each set of its type parameters in `apart` that one call or type gives a
    /// type `none` is a value of: as it is written, and where the text it stands in is itself
    /// read at such a set.
    fn together(
        &self,
        apart: &BTreeSet<TypeParamId>,
    ) -> BTreeMap<Sym, BTreeSet<BTreeSet<TypeParamId>>> {
        let mut found: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        let mut open = vec![(None, BTreeSet::new())];
        while let Some((text, optional)) = open.pop() {
            let holds_none = |ty: TyId| {
                let is_given = |arm: &TypeParamId| optional.contains(arm);
                self.types.ty(ty).may_be_none() || self.arms(ty).iter().any(is_given)
            };
            let here = |given: &&Given| text.is_none() || given.within == text;
            for given in self.given.iter().filter(here) {
                let next = given.args.iter();
                let next = next.filter(|(param, ty)| apart.contains(param) && holds_none(*ty));
                let next: BTreeSet<_> = next.map(|(param, _)| *param).collect();
                if !next.is_empty() && found.entry(given.of).or_default().insert(next.clone()) {
                    open.push((Some(given.of), next));
                }
            }
        }
        found
    }
}
