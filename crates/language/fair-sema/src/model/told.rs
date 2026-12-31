//! What the values of each type parameter are told apart from, and which type parameters one
//! call gives a type that shares a value with that.
//!
//! A type parameter is read as a type of its own, no value of which is one of another type.
//! What is shown of one that is only passed on and compared holds of every type. It may be
//! false of a type that shares a value with one its values are told apart from: of an
//! optional where they are read as values of `T?` or are tested for `none`, and of a text
//! where they are read as values of `T ∪ text`. In `list[T] ∪ list[int]` they are told apart from
//! those of `int`. Where some call gives such types, what the texts that read the type parameters
//! owe is asked again where the values of each that the one call gives one may be the shared ones
//! too.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::symbols::{
    Generic, Group as _, InterfaceId, ProvisionId, Sym, Symbols, TypeParamId,
};
use fair_terms::{Form, Terms};
use fair_types::SignedFiles;
use fair_types::kind::{TyForm, TyId, Types, kinds};

use super::Modelled;

/// A type parameter by which what is shown of a text may be false of a call, with the type that
/// its values are told apart from and that the type given for it shares a value with.
pub type Shared = (TypeParamId, TyId);

/// Each type parameter of a declaration that one call or type gives a type which shares a value
/// with some that its own are told apart from, with each of these.
type Met = BTreeMap<TypeParamId, BTreeSet<TyId>>;

/// What one call or type gives the type parameters of a declaration, with what each stands for
/// there: the sum of the types met and any one type.
type Run = (Met, Vec<(TypeParamId, TyId)>);

/// What std and a design say of the values of their type parameters.
#[derive(Debug)]
pub(super) struct Told {
    /// Each type, `none` among them, that the values of a type parameter are told apart from.
    apart: Met,
    /// The runs of each declaration.
    shared: BTreeMap<Sym, Vec<Run>>,
    /// Each interface that a type provides with such a type parameter that the interface's own
    /// do not say.
    unkept: BTreeMap<InterfaceId, Shared>,
}

impl Told {
    pub(super) fn of(model: &Modelled) -> Told {
        let signed = model.signed();
        let mut reading = Reading {
            signed,
            apart: BTreeMap::new(),
            given: Vec::new(),
        };
        for ty in signed.types().every() {
            reading.of_type(ty);
        }
        for terms in model.bodies().every_terms() {
            reading.of_body(terms);
        }
        let mut hidden = Vec::new();
        for provision in signed
            .names()
            .symbols()
            .every_id()
            .filter_map(ProvisionId::of)
        {
            if let Ok(sig) = signed.sigs().of(provision) {
                hidden.extend(reading.of_provision(sig.provider, sig.interface));
            }
        }
        reading.tell_back();
        let together = reading.together();
        let unkept = hidden.into_iter().filter_map(|(interface, param)| {
            let mut met = together.values().flatten();
            let told = *met.find_map(|met| met.get(&param))?.first()?;
            Some((interface, (param, told)))
        });
        let unkept = unkept.collect();
        let stands = |met: Met| {
            let each = met.keys();
            let each = each.map(|param| (*param, shared_with(signed.types(), &met, *param, &[])));
            let each = each.collect();
            (met, each)
        };
        let shared = together.into_iter();
        let shared = shared.map(|(of, sets)| (of, sets.into_iter().map(stands).collect()));
        Told {
            unkept,
            shared: shared.collect(),
            apart: reading.apart,
        }
    }

    /// Each type that the values of `param` are told apart from.
    pub(super) fn apart(&self, param: TypeParamId) -> impl Iterator<Item = TyId> + '_ {
        self.apart.get(&param).into_iter().flatten().copied()
    }

    /// Those type parameters of `of` that one call or type gives a type which shares a value
    /// with one that its own are told apart from, with the sum of these and any one type beside
    /// each: one run for each such call.
    pub(super) fn shared(
        &self,
        of: Generic,
        symbols: &Symbols,
    ) -> impl Iterator<Item = &[(TypeParamId, TyId)]> {
        let of = declaring(symbols, Some(of), symbols.type_params_of(of));
        let runs = of.and_then(|of| self.shared.get(&of)).into_iter().flatten();
        runs.map(|(_, run)| run.as_slice())
    }

    /// The runs of [`Self::shared`] at which some call reads `terms`. One is left out where
    /// another gives as much to each that `terms` read of it, since what holds there of any
    /// value holds of each of fewer.
    pub(super) fn read_where_shared(
        &self,
        terms: &Terms,
        (types, symbols): (&Types, &Symbols),
    ) -> Vec<&[(TypeParamId, TyId)]> {
        if self.shared.is_empty() {
            return Vec::new();
        }
        let read = terms.types_read().flat_map(|ty| types.ty(ty).params());
        let read = BTreeSet::from_iter(read);
        let of = declaring(symbols, Generic::of(terms.owner()), read.iter().copied());
        let is_within = |less: &Met, more: &Met| {
            let mut less = less.iter().filter(|(param, _)| read.contains(param));
            less.all(|(param, met)| more.get(param).is_some_and(|more| met.is_subset(more)))
        };
        let mut most: Vec<&Run> = Vec::new();
        for run in of.and_then(|of| self.shared.get(&of)).into_iter().flatten() {
            let is_read = run.0.keys().any(|param| read.contains(param));
            if is_read && !most.iter().any(|more| is_within(&run.0, &more.0)) {
                most.retain(|less| !is_within(&less.0, &run.0));
                most.push(run);
            }
        }
        most.into_iter().map(|(_, run)| run.as_slice()).collect()
    }

    /// The type parameter by which a type may not keep what `interface` promises, whatever
    /// a call gives the interface's own.
    pub(super) fn unkept(&self, interface: InterfaceId) -> Option<Shared> {
        self.unkept.get(&interface).copied()
    }

    /// The first of the type parameters `given`, each with the type it stands for, whose type
    /// shares a value with one that its own are told apart from.
    pub(super) fn sharing(
        &self,
        given: &[(TypeParamId, TyId)],
        signed: &SignedFiles,
    ) -> Option<Shared> {
        given.iter().find_map(|(param, ty)| {
            let shares = |told: &TyId| may_share(signed, *ty, (*told, given), &Met::new());
            let told = self.apart(*param).find(shares)?;
            Some((*param, told))
        })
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

/// The sum of any one type, for `param` to stand for, and each type that `met` holds of it. A
/// type parameter of `met` in one of these stands for its own such sum, or for any one type
/// where that sum is one of those `within` which this one stands.
fn shared_with(types: &Types, met: &Met, param: TypeParamId, within: &[TypeParamId]) -> TyId {
    let within = [within, &[param]].concat();
    let stand = |param: &TypeParamId| {
        if within.contains(param) {
            types.any_with(*param, [])
        } else {
            shared_with(types, met, *param, &within)
        }
    };
    let with = met.get(&param).into_iter().flatten().map(|told| {
        let mut read = types.ty(*told).params();
        read.retain(|param| met.contains_key(param));
        let stand: Vec<TyId> = read.iter().map(stand).collect();
        types.filled(*told, &read, &stand)
    });
    types.any_with(param, with)
}

/// The type parameter `ty` is under its refinements.
fn param_of(types: &Types, ty: TyId) -> Option<kinds::Param> {
    match types.kind(types.unrefined(ty)) {
        TyForm::Param(param) => Some(*param),
        _ => None,
    }
}

/// The type parameter that `ty` is where a declaration reads it.
fn read_of(types: &Types, ty: TyId) -> Option<TypeParamId> {
    match param_of(types, ty)? {
        kinds::Param::Given(param) => Some(param),
        kinds::Param::Own(_) | kinds::Param::Unshown => None,
    }
}

/// Each type that a value of `ty` is of one of, `none` among them.
fn arms(types: &Types, ty: TyId) -> Vec<TyId> {
    let form = types.kind(types.unrefined(ty));
    if !matches!(form, TyForm::Optional(_) | TyForm::Sum(_)) {
        return vec![ty];
    }
    let mut arms: Vec<TyId> = types.ty(ty).arms_of().iter().map(|arm| arm.id()).collect();
    if types.ty(ty).holds_none() {
        arms.push(types.none_alone());
    }
    arms
}

/// Each type parameter that `ty` is or holds in one of its parts, with the type of the values
/// that its own are told apart from where those of `ty` are told apart from those of `told`: the
/// `S` of `list[S]` from `int` where they are from those of `list[int]`.
fn told_of(types: &Types, ty: TyId, told: TyId) -> Vec<Shared> {
    let mut found = Vec::new();
    let mut open = vec![(ty, told)];
    while let Some((ty, told)) = open.pop() {
        for one in arms(types, ty) {
            for other in arms(types, told) {
                match read_of(types, one) {
                    Some(param) if read_of(types, other) != Some(param) => {
                        found.push((param, other));
                    }
                    Some(_) => {}
                    None => open.extend(types.parts_beside(one, other).into_iter().flatten()),
                }
            }
        }
    }
    found
}

/// Each type that `told`, which a declaration tells the values of a type parameter apart from,
/// is where the declaration's own stand for `own`. None where it is a type parameter that `own`
/// does not say, which may be any type.
fn told_at(types: &Types, told: TyId, own: &[(TypeParamId, TyId)]) -> Option<Vec<TyId>> {
    let Some(param) = read_of(types, told) else {
        // One given a type that holds a type parameter is left as it is written: a function that
        // calls itself at a greater type each time would tell of one more type without end.
        let ends = own
            .iter()
            .filter(|(_, ty)| read_of(types, *ty).is_some() || !types.ty(*ty).reads_param());
        let (params, stand): (Vec<_>, Vec<_>) = ends.copied().unzip();
        return Some(vec![types.filled(told, &params, &stand)]);
    };
    let stands = own.iter().filter(|(one, _)| *one == param);
    let stands: Vec<TyId> = stands.flat_map(|(_, ty)| arms(types, *ty)).collect();
    (!stands.is_empty()).then_some(stands)
}

/// Whether some value of `ty` may be one of the type `told`, read where type parameters stand for
/// `own`. A type parameter is a type of its own there, but for each type that `met` says it
/// shares a value with.
fn may_share(
    signed: &SignedFiles,
    ty: TyId,
    (told, own): (TyId, &[(TypeParamId, TyId)]),
    met: &Met,
) -> bool {
    let types = signed.types();
    let at = told_at(types, told, own);
    let known = |one, other| {
        let met = read_of(types, one).and_then(|param| met.get(&param));
        met.is_some_and(|met| met.contains(&other))
    };
    arms(types, ty).into_iter().any(|one| {
        let is_param = param_of(types, one).is_some();
        let Some(at) = &at else {
            return !is_param || known(one, told);
        };
        at.iter().any(|other| {
            if is_param || param_of(types, *other).is_some() {
                let is_same = types.unrefined(one) == types.unrefined(*other);
                is_same || known(one, *other) || known(*other, one)
            } else {
                signed.share_a_value(one, *other)
            }
        })
    })
}

/// The types that one call or type gives the type parameters of a declaration.
#[derive(Debug)]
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
    signed: &'m SignedFiles,
    apart: Met,
    given: Vec<Given>,
}

impl Reading<'_> {
    /// Takes in that the text of `within`, where that is known, gives `args` to type
    /// parameters of `of`.
    fn give(&mut self, within: Option<Generic>, of: Generic, args: Vec<(TypeParamId, TyId)>) {
        let (types, symbols) = (self.signed.types(), self.signed.names().symbols());
        let read = args.iter().flat_map(|(_, ty)| types.ty(*ty).params());
        let within = declaring(symbols, within, read);
        let own = args.iter().map(|(param, _)| *param);
        if let Some(of) = declaring(symbols, Some(of), own) {
            self.given.push(Given { within, of, args });
        }
    }

    /// Takes in that a type gives `args` to the type parameters of `of`.
    fn give_all(&mut self, of: Generic, args: &[TyId]) {
        let own = self.signed.names().symbols().type_params_of(of).into_iter();
        self.give(None, of, own.zip(args.iter().copied()).collect());
    }

    /// Takes in that `provider` provides `interface`: a call through the interface gives the
    /// provider's type parameters what it gives the interface's own that stand for them.
    /// Gives each interface with each type parameter of the provider that none of its own
    /// stands for.
    fn of_provision(&mut self, provider: TyId, interface: TyId) -> Vec<(InterfaceId, TypeParamId)> {
        let mut hidden = Vec::new();
        let (types, symbols) = (self.signed.types(), self.signed.names().symbols());
        let TyForm::Met(kinds::Met(met)) = types.kind(interface) else {
            return hidden;
        };
        for (of, args) in met {
            let own = symbols.type_params_of(Generic::Interface(*of));
            let stands = own.into_iter().zip(args);
            let stands: Vec<_> = stands
                .filter_map(|(own, arg)| Some((read_of(types, *arg)?, types.param_alone(own))))
                .collect();
            let mut left = BTreeSet::from_iter(types.ty(provider).params());
            left.retain(|param| stands.iter().all(|(told, _)| told != param));
            hidden.extend(left.into_iter().map(|param| (*of, param)));
            if let Some((param, _)) = stands.first() {
                self.give(None, symbols.owner(*param), stands);
            }
        }
        hidden
    }

    fn of_type(&mut self, ty: TyId) {
        let types = self.signed.types();
        match types.kind(ty) {
            // A value of another arm may be one of the parameter's own values.
            TyForm::Optional(_) | TyForm::Sum(_) => self.tell(&arms(types, ty)),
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
                let shapes = self.signed.shapes();
                let written = shapes.refine_over(*by);
                if let Some(stated) = Generic::of(shapes.refine_owner(*by)) {
                    let mut args = types.stands_for(written, *of);
                    let mut left = types.ty(written).params();
                    left.retain(|param| args.iter().all(|(told, _)| told != param));
                    let parts = types.ty(*of).parts_within();
                    for param in left {
                        args.extend(parts.iter().map(|part| (param, *part)));
                    }
                    self.give(None, stated, args);
                }
            }
            _ => {}
        }
    }

    /// Takes in that the values of each of `arms` are told apart from those of each other.
    fn tell(&mut self, arms: &[TyId]) {
        for (at, ty) in arms.iter().enumerate() {
            let others = arms.iter().enumerate().filter(|(other, _)| *other != at);
            for (param, told) in
                others.flat_map(|(_, told)| told_of(self.signed.types(), *ty, *told))
            {
                self.apart.entry(param).or_default().insert(told);
            }
        }
    }

    fn of_body(&mut self, terms: &Terms) {
        let within = Generic::of(terms.owner());
        let (types, symbols) = (self.signed.types(), self.signed.names().symbols());
        for call in terms.calls() {
            if let Form::Call(callee, given, _) = call.term.form()
                && let Some(of) = callee.generic(symbols)
            {
                let args = symbols.type_params_of(of).into_iter().zip(given.iter());
                let args = args.filter_map(|(param, given)| Some((param, given.ty()?)));
                self.give(within, of, args.collect());
            }
        }
        // A pattern does not say what type it tests, so each the body reads may be the one.
        if terms.tests_none() {
            for param in terms.types_read().flat_map(|ty| types.ty(ty).params()) {
                self.apart
                    .entry(param)
                    .or_default()
                    .insert(types.none_alone());
            }
        }
    }

    /// Takes in that what the values of a type parameter are told apart from, those of each that
    /// is given for it are told apart from too.
    fn tell_back(&mut self) {
        let types = self.signed.types();
        let mut back: BTreeMap<TypeParamId, Vec<(TyId, &Given)>> = BTreeMap::new();
        for given in &self.given {
            for (param, ty) in &given.args {
                if types.ty(*ty).reads_param() {
                    back.entry(*param).or_default().push((*ty, given));
                }
            }
        }
        let each = self.apart.iter();
        let mut open: Vec<Shared> = each
            .flat_map(|(param, told)| told.iter().map(|told| (*param, *told)))
            .collect();
        while let Some((param, told)) = open.pop() {
            for (ty, given) in back.get(&param).into_iter().flatten() {
                let at = told_at(types, told, &given.args).unwrap_or_else(|| vec![told]);
                for (read, other) in at.iter().flat_map(|told| told_of(types, *ty, *told)) {
                    if self.apart.entry(read).or_default().insert(other) {
                        open.push((read, other));
                    }
                }
            }
        }
    }

    /// By declaration, what each call or type gives its type parameters that shares a value with
    /// what their own are told apart from: as it is written, and where the text it stands in is
    /// itself read at such types.
    fn together(&self) -> BTreeMap<Sym, BTreeSet<Met>> {
        let mut found: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        let mut open = vec![(None, Met::new())];
        while let Some((text, met)) = open.pop() {
            let here = |given: &&Given| text.is_none() || given.within == text;
            for given in self.given.iter().filter(here) {
                let mut next = Met::new();
                for (param, ty) in &given.args {
                    let told = self.apart.get(param).into_iter().flatten();
                    let told = told
                        .filter(|told| may_share(self.signed, *ty, (**told, &given.args), &met));
                    for told in told {
                        next.entry(*param).or_default().insert(*told);
                    }
                }
                if !next.is_empty() && found.entry(given.of).or_default().insert(next.clone()) {
                    open.push((Some(given.of), next));
                }
            }
        }
        found
    }
}
