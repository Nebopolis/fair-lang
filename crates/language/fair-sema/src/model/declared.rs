//! A declaration of a design as its model hands it out: a borrowed handle
//! that answers what it is called, where it is, and every place that names
//! it, and never gives out the symbol it stands for.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::marker::PhantomData;
use std::num::NonZeroU32;

use fair_base::{Cited, CitedText, Name, NodePath};
use fair_lang_base::{Reported, Span};
use fair_syntax::NodeRef;

use crate::form::{BodyKey, EffectParts, FnParts, KeptRule, ValueParts, Valued};
use crate::route::{DeclaredRange, Promise, Route};
use crate::term::{Opened, Viewed};
use fair_names::layout::LaidOut;
use fair_names::scope::occurs::NameWritten;
use fair_names::symbols::{
    AliasId, Callable, ConstId, Doer, EnumId, FieldId, FieldOwner, Group, Holder, InterfaceId,
    MachineId, ModuleId, OpId, RecordId, Routine, RuleId, Sym, SymbolKind, TypeParamId, VariantId,
};
use fair_names::with_kinds;
use fair_terms::{
    Arose, Atom, Callee, Constructed, FieldSource, Form, Operation, Owed, PlaceRoot, ReadBy,
    TermRef, Terms,
};
use fair_types::OpSig;
use fair_types::asks::{Ask, RefineId, Shapes};
use fair_types::kind::{TyForm, TyId, Types};
use fair_types::taken::Headed as _;
use fair_value::{EvalValue, ValueOf};

use super::applied::HasAttrs as _;
use super::effects::Waiting;
use super::flow::HasFlows as _;
use super::handles::{Blocking, Graded};
use super::lines::AttrRef;
use super::place::{Place, PlaceAt, Reach, ReachAt};
use super::reach::Reaching;
use super::value::ModelValue;
use super::{HasMachines as _, Modelled};
use fair_names::symbols::forms::StatePlace;

/// The kind of a declaration that is any kind.
#[derive(Debug)]
pub enum Any {}

/// A kind a declaration may be: [`Any`], a kind of [`kind`], or a group of them.
pub trait Kind {
    /// The symbol id or group for declarations of this kind.
    type Id: Group;
}

/// A kind that is one kind of names' table.
pub trait OneKind: Kind {
    /// The kind.
    const KIND: SymbolKind;
}

/// A kind whose declarations have a body: a rule, a callable, a doer, an
/// effect, a const's value or a field's default.
pub trait Bodied: Kind {
    /// What its body is viewed as.
    type Parts: ?Sized + 'static;

    /// The body of `of`, viewed, where it has one: the kind's hook, which
    /// readers reach through `Declared::view`.
    fn view(of: Declared<'_, Self>) -> Option<Viewed<'_, Self::Parts>>
    where
        Self: Sized;
}

/// A type declaration whose refinements may be answered by `via met_by`: a
/// `record` or a `type` alias.
pub trait RefinedType: Kind {
    /// Every refinement stated directly on `of`.
    fn own_refines(of: Declared<'_, Self>) -> BTreeSet<RefineId>
    where
        Self: Sized;
}

/// A declaration a call is of, which a `clock.limit` may bound: an op or an effect.
pub trait Limitable: Kind {}

impl Limitable for kind::Op {}
impl Limitable for kind::Method {}

impl Limitable for kind::Effect {}

/// A kind every declaration of which is also of the kind `G`.
pub trait SubKind<G>: Kind {}

/// The declaration handle kind for one typed symbol id.
pub trait IdKind: Group {
    /// The handle kind whose id is `Self`.
    type Kind: OneKind + Kind<Id = Self>;
}

impl Kind for Any {
    type Id = Sym;
}

/// Each kind of names' table as a kind a handle may be: its marker, the id
/// it narrows to, that it is a kind of `Any`, and its one kind. A kind
/// names adds is a kind here with no more written.
macro_rules! handle_kinds {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        /// The kinds a declaration's handle may be: one for each kind of
        /// symbol, and the groups of them.
        pub mod kind {
            $( $(#[$doc])* #[derive(Debug)] pub enum $kind {} )*
            /// What a step takes: a variant of the machine's events, or an op served.
            #[derive(Debug)]
            pub enum Event {}
            /// What a flow carries: an op, an event or a record.
            #[derive(Debug)]
            pub enum Item {}
            /// A function, or a definition of an op that writes nothing.
            #[derive(Debug)]
            pub enum CallableDecl {}
            /// An effect, or a definition of an op that writes.
            #[derive(Debug)]
            pub enum DoerDecl {}
            /// A function, an effect, or a definition of an op.
            #[derive(Debug)]
            pub enum RoutineDecl {}
        }

        $(
            impl Kind for kind::$kind {
                type Id = fair_names::symbols::$view;
            }

            impl IdKind for fair_names::symbols::$view {
                type Kind = kind::$kind;
            }

            impl SubKind<Any> for kind::$kind {}

            impl OneKind for kind::$kind {
                const KIND: SymbolKind = SymbolKind::$kind;
            }
        )*
    };
}

with_kinds!(handle_kinds);

/// The group kinds of declarations, each the group of ids a handle of it
/// narrows to, with the kinds every declaration of which is one of it. A
/// handle of a member widens to a handle of the group.
macro_rules! handle_groups {
    ($( $kind:ident => $group:ty: [$($member:ident),*]; )*) => {
        $(
            impl Kind for kind::$kind {
                type Id = $group;
            }

            impl SubKind<Any> for kind::$kind {}

            $(
                impl SubKind<kind::$kind> for kind::$member {}

                impl<'m> From<Declared<'m, kind::$member>> for Declared<'m, kind::$kind> {
                    fn from(of: Declared<'m, kind::$member>) -> Declared<'m, kind::$kind> {
                        Declared::of(of.model, of.sym())
                    }
                }
            )*
        )*
    };
}

handle_groups! {
    Event => crate::model::machine::Event: [Variant, Op];
    Item => crate::flow::FlowItem: [Op, Variant, Record];
    CallableDecl => Callable: [Fn, Answer, Method];
    DoerDecl => Doer: [Effect, Answer, Method];
    RoutineDecl => Routine: [Fn, Effect, Answer, Method, CallableDecl, DoerDecl];
}

// The key each bodied kind keeps its body under.
macro_rules! bodied {
    ($($kind:ident: $parts:ty = $key:expr;)*) => {$(
        impl Bodied for kind::$kind {
            type Parts = $parts;

            fn view(of: Declared<'_, Self>) -> Option<Viewed<'_, $parts>> {
                of.model.bodies().view($key(of.id()))
            }
        }
    )*};
}

bodied! {
    Rule: KeptRule = std::convert::identity;
    CallableDecl: FnParts = std::convert::identity;
    DoerDecl: EffectParts = std::convert::identity;
    Effect: EffectParts = std::convert::identity;
    Const: ValueParts = Valued::Const;
    Field: ValueParts = Valued::Default;
}

/// A declaration of a design's model, of the kind `K`. It is valid while
/// the model is borrowed, and a reader keeps its path or its node past
/// the borrow.
pub struct Declared<'m, K> {
    pub(crate) model: &'m Modelled,
    sym: Sym,
    kind: PhantomData<fn() -> K>,
}

impl<K> Clone for Declared<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Declared<'_, K> {}

impl<K> std::fmt::Debug for Declared<'_, K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Declared").field(&self.path()).finish()
    }
}

impl<K> PartialEq for Declared<'_, K> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl<K> Eq for Declared<'_, K> {}

/// A declaration of std, held past the borrow of the model it was found in:
/// the same declaration in every model read over that std. Natives hold
/// what they read of std as these, found once. Only std's role lookup
/// ([`Roles::required_held`](super::roles::Roles::required_held)) makes one,
/// and only [`Declared::std`] reads it.
pub struct Held<K> {
    sym: Sym,
    kind: PhantomData<fn() -> K>,
}

impl<K> Clone for Held<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Held<K> {}

impl<K> std::fmt::Debug for Held<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Held").field(&self.sym).finish()
    }
}

impl<'m, K> Declared<'m, K> {
    /// This declaration held past the model's borrow, none for a design's:
    /// only std's role lookup makes a `Held`.
    pub(super) fn held(self) -> Option<Held<K>> {
        (!self.model.signed().names().symbols().is_design(self.sym)).then_some(Held {
            sym: self.sym,
            kind: PhantomData,
        })
    }

    /// The declaration of std `held`, in the model this handle is of, which
    /// is over the std it was found in.
    #[must_use]
    pub fn std<J>(self, held: Held<J>) -> Declared<'m, J> {
        Declared::of(self.model, held.sym)
    }
}

// In the order declared, and then by the model, so the order agrees with `==`.
impl<K> Ord for Declared<'_, K> {
    fn cmp(&self, other: &Self) -> Ordering {
        let at = |one: &Self| std::ptr::from_ref(one.model).addr();
        self.sym
            .cmp(&other.sym)
            .then_with(|| at(self).cmp(&at(other)))
    }
}

impl<K> PartialOrd for Declared<'_, K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<'m, K> Declared<'m, K> {
    pub(crate) const fn of(model: &'m Modelled, sym: Sym) -> Declared<'m, K> {
        Declared {
            model,
            sym,
            kind: PhantomData,
        }
    }

    /// The model this declaration belongs to.
    #[must_use]
    pub const fn owner(&self) -> &'m Modelled {
        self.model
    }

    /// The symbol identifying this declaration.
    #[must_use]
    pub const fn sym(&self) -> Sym {
        self.sym
    }

    /// The value that names the declaration, bound to its model.
    #[must_use]
    pub const fn value(self) -> ModelValue<'m> {
        ModelValue::node(self.model, self.sym)
    }

    /// The typed symbol id or group identifying this declaration.
    #[must_use]
    pub fn id(&self) -> K::Id
    where
        K: Kind,
    {
        match K::Id::of(self.sym) {
            Some(id) => id,
            None => unreachable!("a handle holds a symbol of its kind"),
        }
    }

    /// The name it is declared by.
    #[must_use]
    pub fn name(&self) -> &'m Name {
        self.model.signed().names().symbols().get(self.sym).name()
    }

    /// Its path as a message cites it: from the design's top folder.
    #[must_use]
    pub fn path(&self) -> NodePath {
        self.model.signed().names().symbols().path(self.sym)
    }

    /// The node of the form that declares it; none for a member or a folder.
    #[must_use]
    pub fn at(&self) -> Option<NodeRef> {
        self.model.signed().names().symbols().node(self.sym)
    }

    /// The node of the form that declares it where the design's own files
    /// write it; none for std's, a member or a folder.
    #[must_use]
    pub fn at_design(&self) -> Option<NodeRef> {
        self.at().filter(|node| !node.file.is_std())
    }
}

impl<K: Kind> Declared<'_, K>
where
    K::Id: fair_names::symbols::Declares,
    <K::Id as fair_names::symbols::SymbolFacts>::At: Into<NodeRef>,
{
    /// The node of the form that declares it.
    #[must_use]
    pub fn node(&self) -> NodeRef {
        self.model.signed().names().symbols().at(self.id()).into()
    }
}

impl<'m, K: Kind> Declared<'m, K> {
    /// Whether it is an export: a declaration of a form of its own that another folder may name.
    #[must_use]
    pub fn exported(&self) -> bool {
        ModuleId::of(self.sym).is_none()
            && self.at().is_some()
            && self
                .model
                .signed()
                .names()
                .symbols()
                .get(self.sym)
                .exported()
    }

    /// What kind of declaration it is.
    #[must_use]
    pub const fn kind(&self) -> SymbolKind {
        self.sym.kind()
    }

    /// The folder or module it is declared in, or is.
    #[must_use]
    pub fn module(&self) -> Declared<'m, kind::Module> {
        Declared::of(
            self.model,
            self.model.signed().names().symbols().module_of(self.sym),
        )
    }

    /// The declaration it is declared in; none for a top folder.
    #[must_use]
    pub fn above(&self) -> Option<Declared<'m, Any>> {
        let above = self.sym.above(self.model.signed().names().symbols())?;
        Some(Declared::of(self.model, above))
    }

    /// The member of it written `name`: a field of a record or a variant
    /// of an enum.
    #[must_use]
    pub fn member(&self, name: &Name) -> Option<Declared<'m, Any>> {
        let sym = self
            .model
            .signed()
            .names()
            .symbols()
            .child(self.sym, name)?;
        Some(Declared::of(self.model, sym))
    }

    /// The members that a value of it holds, in the order written: the
    /// fields of a record or a variant, or the variants of an enum. No
    /// other kind has any: an alias names another type's, and a unit or an
    /// interface holds none.
    pub fn members(&self) -> impl Iterator<Item = Declared<'m, Any>> + use<'m, K> {
        let symbols = self.model.signed().names().symbols();
        let layouts = self.model.signed().names().layouts();
        let members: Vec<Sym> = if let Some(variant) = VariantId::of(self.sym) {
            (layouts.payload_fields(variant).and_then(Result::ok))
                .into_iter()
                .flatten()
                .map(Sym::from)
                .collect()
        } else if let Some(owner) = FieldOwner::of(self.sym) {
            (symbols.under::<FieldId>(owner).iter())
                .map(|&id| id.into())
                .collect()
        } else if let Some(one) = EnumId::of(self.sym) {
            (symbols.variants(one).iter())
                .map(|&id| id.into())
                .collect()
        } else {
            Vec::new()
        };
        let model = self.model;
        members.into_iter().map(move |sym| Declared::of(model, sym))
    }

    /// Every place that names it, its declaration included, in the order
    /// of the files and the bytes.
    pub fn names(&self) -> impl Iterator<Item = NameWritten> + use<'m, K> {
        let written = self.model.declarations().named.get(&self.sym);
        written.into_iter().flatten().copied()
    }

    /// The name or member node that declares it, none where no name does.
    #[must_use]
    pub fn declared_name(&self) -> Option<NodeRef> {
        self.names()
            .find(|name| name.declares)
            .map(|name| name.node)
    }

    /// It as a declaration of any kind.
    #[must_use]
    pub const fn any(self) -> Declared<'m, Any> {
        Declared::of(self.model, self.sym)
    }

    /// It as a declaration of the kind `J`, where it is one.
    #[must_use]
    pub fn as_kind<J: SubKind<K>>(self) -> Option<Declared<'m, J>> {
        J::Id::of(self.sym).map(|_| Declared::of(self.model, self.sym))
    }

    /// Whether an attribute of the type `mark` is in effect on it.
    #[must_use]
    pub fn carries(&self, mark: Declared<'_, kind::Record>) -> bool {
        self.model
            .applied()
            .carries(Holder::Decl(self.sym), mark.id())
    }

    /// The attributes written on it, in the order written.
    pub fn attrs(&self) -> impl Iterator<Item = AttrRef<'m>> + use<'m, K> {
        let model = self.model;
        let own = model.applied().own(Holder::Decl(self.sym));
        own.iter().map(move |id| AttrRef::of(model, *id))
    }

    /// The declarations the set `field` of the attribute `mark` on it names:
    /// none where it carries none, or one whose value does not read.
    pub(super) fn names_by(&self, mark: RecordId, field: FieldId) -> BTreeSet<Sym> {
        let model = self.model;
        let field = Declared::<kind::Field>::of(model, field.symbol());
        let written = (self.attrs())
            .find(|attr| attr.record().id() == mark)
            .and_then(|attr| attr.gives(field))
            .and_then(|term| term.written(model.signed().names(), model.signed()))
            .and_then(|written| written.into_whole().ok());
        let Some(ValueOf::Set(each)) = written else {
            return BTreeSet::new();
        };
        each.iter().filter_map(ValueOf::named).collect()
    }

    /// The rules `via holds_by` on it says show it: none where it carries none, and
    /// none that [`Self::misnamed`] gives.
    #[must_use]
    pub fn holds_by(&self) -> Vec<Declared<'m, kind::Rule>> {
        let named = self.named_reasons().into_iter();
        named
            .filter(|rule| self.misnames(*rule).is_none())
            .collect()
    }

    /// Each rule `via holds_by` on it names that shows nothing of it, and why.
    #[must_use]
    pub fn misnamed(&self) -> Vec<(Declared<'m, kind::Rule>, Misnamed)> {
        let named = self.named_reasons().into_iter();
        named
            .filter_map(|rule| Some((rule, self.misnames(rule)?)))
            .collect()
    }

    /// Whether it, or a rule it names, reads an op of an interface at any depth, so
    /// that what the interface promises may show it.
    #[must_use]
    pub fn rests_on_a_promise(&self) -> bool {
        let reads = match (RuleId::of(self.sym()), Callable::of(self.sym())) {
            (Some(rule), _) => self.model.handle::<kind::Rule>(rule).reads_an_interface(),
            (None, Some(body)) => self.model.calls_an_interface(vec![Callee::from(body)]),
            (None, None) => false,
        };
        let mut reasons = self.reasons_in_turn().into_iter();
        reads || reasons.any(|rule| rule.reads_an_interface())
    }

    /// Each rule `via holds_by` on it names, and each those name in turn.
    pub(super) fn reasons_in_turn(&self) -> Vec<Declared<'m, kind::Rule>> {
        let (mut next, mut seen) = (self.named_reasons(), BTreeSet::new());
        let mut each = Vec::new();
        while let Some(rule) = next.pop() {
            if seen.insert(rule.sym()) {
                next.extend(rule.named_reasons());
                each.push(rule);
            }
        }
        each
    }

    /// Each rule `via holds_by` on it names, one that shows nothing of it too.
    pub(super) fn named_reasons(&self) -> Vec<Declared<'m, kind::Rule>> {
        let (model, vocab) = (self.model, self.model.vocab());
        let named = self.names_by(vocab.holds_by, vocab.holds_by_rules);
        (named.into_iter().filter_map(RuleId::of))
            .map(|rule| model.handle(rule))
            .collect()
    }

    /// Why `rule` shows nothing of this, where it does not.
    fn misnames(&self, rule: Declared<'m, kind::Rule>) -> Option<Misnamed> {
        let on = RuleId::of(self.sym()).map(|on| self.model.handle::<kind::Rule>(on));
        if on.is_some_and(|on| on.is_promised()) {
            return Some(Misnamed::OnAPromise);
        }
        if !rule.is_must() {
            return Some(Misnamed::NotMust);
        }
        if (rule.route()).is_none_or(|route| route.for_inputs().is_none()) {
            return Some(Misnamed::OfNoCall);
        }
        // What shows a rule of a contract shows the answer to it.
        let under = on.and_then(|on| on.callable().filter(Declared::is_stated_alone));
        let is_beside = |under: Declared<'m, kind::CallableDecl>| {
            (rule.callable()).is_some_and(|of| of.sym() == under.sym())
        };
        if under.is_some_and(is_beside) {
            return Some(Misnamed::OfTheSameContract);
        }
        let in_turn = rule.reasons_in_turn();
        let mut each = in_turn.iter().chain([&rule]);
        // A law may rest on a promise, and then shows none.
        let callable = Callable::of(self.sym())
            .filter(|of| !matches!(of, Callable::Fn(of) if self.model.law_marked(*of)));
        if let Some(of) = callable.or(under.map(|under| under.id())) {
            let calls = each.clone().flat_map(Declared::called).collect();
            if self.model.promises_rest_on(calls, of) {
                return Some(Misnamed::ByAPromise);
            }
        }
        (each.any(|one| one.sym() == self.sym())).then_some(Misnamed::RestsOnThis)
    }
}

/// The answer `via met_by` states of what carries it.
#[derive(Clone, Debug)]
pub struct StatedAnswer<'m> {
    /// The local of each parameter of what carries it, in the signature's order.
    pub params: Box<[fair_terms::LocalRef<'m>]>,
    /// The value it gives, over those.
    pub gives: fair_terms::TermRef<'m>,
}

/// Why `via met_by` states no answer of what carries it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Misanswered {
    /// Its body gives the value.
    Given,
    /// Nothing is stated of the value that an answer could meet.
    Unstated,
    /// The answer rests on what it is to answer for.
    OfItself,
    /// What carries it is an interface's op, which each type that provides the interface
    /// answers by a definition of its own.
    OfAnInterface,
}

/// Why a rule that `via holds_by` names shows nothing of what carries it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Misnamed {
    /// What carries it is a rule of an interface's op, which each type that
    /// provides the interface keeps by a definition of its own.
    OnAPromise,
    /// It is no `must` rule, so a design where it is false may pass.
    NotMust,
    /// It is under no function that gives a value, so it says nothing of a call.
    OfNoCall,
    /// Both are under one function that no body gives, so each asks something of its answer.
    OfTheSameContract,
    /// It rests on what an interface promises, and that promise rests on what is stated or
    /// shown of what carries it.
    ByAPromise,
    /// It rests on what carries it.
    RestsOnThis,
}

impl Modelled {
    /// Each declaration of the kind `K` in every layer, std's first, in the order declared.
    pub fn every<K: Kind>(&self) -> impl Iterator<Item = Declared<'_, K>> {
        self.of_kind(self.signed().names().symbols().every_id())
    }

    /// Each declaration of the kind `K`, std's and the design's, in the order declared.
    pub fn declared<K: Kind>(&self) -> impl Iterator<Item = Declared<'_, K>> {
        self.of_kind(self.signed().names().symbols().ids())
    }

    /// Each declaration of the kind `K` the design declares, std's left out.
    pub fn declared_by_design<K: Kind>(&self) -> impl Iterator<Item = Declared<'_, K>> {
        self.of_kind(self.signed().names().symbols().design_ids())
    }

    /// Each refinement written on a declaration's type or record invariant in
    /// this design that is reached from a declaration that is to have a value
    /// (`const`, `var`, field, parameter, or effect/op/function result, or an
    /// arm of a sum in any of those).
    pub fn declared_refinements(&self) -> impl Iterator<Item = RefinedDecl<'_>> {
        let signed = self.signed();
        let sigs = signed.sigs();
        let types = signed.types();
        let shapes = signed.shapes();
        let own = signed.refined_types();
        let mut visited = BTreeSet::new();
        let mut found = BTreeMap::new();
        for decl in self.declared_by_design::<Any>() {
            for ty in sigs.stated_types(decl.sym()) {
                collect_valued_refines(ty, types, shapes, &own, &mut visited, &mut found);
            }
        }
        found.into_iter().map(|(refine, ty)| RefinedDecl {
            model: self,
            refine,
            ty,
        })
    }

    fn rules_under(&self) -> &RulesUnder {
        self.rules_under.get_or_init(|| {
            let mut routines = BTreeSet::new();
            let mut nontrivial_routines = BTreeSet::new();
            let mut by_doer: BTreeMap<Doer, Vec<RuleId>> = BTreeMap::new();
            let mut by_machine: BTreeMap<MachineId, Vec<RuleId>> = BTreeMap::new();
            for rule in self
                .declared::<kind::Rule>()
                .filter(|rule| rule.view().is_some())
            {
                let nontrivial = !rule.is_tautology() && !rule.has_tautological_subexpr();
                if let Some(callable) = rule.callable()
                    && let Some(routine) = Routine::of(callable.sym())
                {
                    routines.insert(routine);
                    if nontrivial {
                        nontrivial_routines.insert(routine);
                    }
                }
                if let Some(doer) = rule.doer() {
                    if let Some(routine) = Routine::of(doer.sym()) {
                        routines.insert(routine);
                        if nontrivial {
                            nontrivial_routines.insert(routine);
                        }
                    }
                    by_doer.entry(doer.id()).or_default().push(rule.id());
                }
                if let Some(machine) = rule.machine() {
                    by_machine.entry(machine.id()).or_default().push(rule.id());
                }
            }
            RulesUnder {
                routines,
                nontrivial_routines,
                by_doer,
                by_machine,
            }
        })
    }

    fn of_kind<'m, K: Kind>(
        &'m self,
        syms: impl Iterator<Item = Sym> + 'm,
    ) -> impl Iterator<Item = Declared<'m, K>> {
        syms.filter(|sym| K::Id::of(*sym).is_some())
            .map(|sym| Declared::of(self, sym))
    }
}

impl<'m, K: Bodied> Declared<'m, K> {
    /// Its body as written, sound or not: a field's default, a const's value.
    #[must_use]
    pub fn view(&self) -> Option<Viewed<'m, K::Parts>> {
        K::view(*self)
    }

    /// Its body, where it reads, or why it does not.
    ///
    /// # Errors
    /// Its body failed, with the error it is shown by.
    pub fn open(&self) -> Result<Option<Opened<'m, K::Parts>>, &'m Reported> {
        self.view().map(|viewed| viewed.opened()).transpose()
    }

    /// Its body, where it has one that reads.
    #[must_use]
    pub fn sound(&self) -> Option<Opened<'m, K::Parts>> {
        self.open().ok().flatten()
    }
}

impl<'m> Declared<'m, kind::Answer> {
    /// The op it answers, where its line reads.
    #[must_use]
    pub fn op(&self) -> Option<Declared<'m, kind::Op>> {
        let sig = self.model.signed().sigs().of(self.id()).ok()?;
        Some(Declared::of(self.model, sig.op.symbol()))
    }

    /// Whether its body states its result.
    #[must_use]
    pub fn states(&self) -> bool {
        self.model.bodies().states(self.id())
    }

    /// The node of each `send` and call of an op a flow carries that it makes, where its op
    /// writes, at any depth of its `do`, its rules and what they call, and that no rule of its
    /// op names: a step that calls the op through its interface makes what the rules name
    /// alone.
    pub fn unnamed(&self) -> impl Iterator<Item = NodeRef> + use<'m> {
        let model: &'m Modelled = self.model;
        model.flows().unnamed(self.id())
    }

    /// Each rule on the op it answers, as asked of it.
    pub fn promises(&self) -> impl Iterator<Item = Promised<'m>> + use<'m> {
        let answer = *self;
        let promises: Vec<_> = self
            .op()
            .into_iter()
            .flat_map(|op| op.promises())
            .map(|(_, promise)| Promised { answer, promise })
            .collect();
        promises.into_iter()
    }
}

impl Declared<'_, kind::Interface> {
    /// Whether this interface declares or includes at least one op, or may: what it
    /// states or includes did not read.
    #[must_use]
    pub fn has_ops(&self) -> bool {
        let layout = LaidOut::found(self.model.signed().names().layouts(), self.id());
        layout
            .and_then(|res| res.as_ref().ok())
            .is_none_or(fair_names::layout::Layout::may_have_member)
    }
}

impl<'m, K: RefinedType> Declared<'m, K> {
    /// The value `via met_by` on this declaration states, where it is valid.
    #[must_use]
    pub fn met_by(&self) -> Option<fair_terms::TermRef<'m>> {
        self.check_met_by()?.ok()
    }

    /// The `via met_by` on this declaration that states no answer of it, and why.
    #[must_use]
    pub fn misanswered(&self) -> Option<(AttrRef<'m>, Misanswered)> {
        self.check_met_by()?.err()
    }

    fn check_met_by(&self) -> Option<Result<fair_terms::TermRef<'m>, (AttrRef<'m>, Misanswered)>> {
        let (mark, answer) = stated_answer_on(self)?;
        let refines = K::own_refines(*self);
        if refines.is_empty() {
            return Some(Err((mark, Misanswered::Unstated)));
        }
        let gives = answer?;
        if answer_assumes_refines(self.model, gives, &refines) {
            return Some(Err((mark, Misanswered::OfItself)));
        }
        Some(Ok(gives))
    }
}

impl RefinedType for kind::Record {
    fn own_refines(of: Declared<'_, Self>) -> BTreeSet<RefineId> {
        let signed = of.model.signed();
        let shapes = signed.shapes();
        let mut refines = BTreeSet::new();
        if let Some(inv) = shapes.invariant(of.id()) {
            refines.insert(inv);
        }
        let sigs = signed.sigs();
        for field in signed
            .names()
            .symbols()
            .under::<FieldId>(FieldOwner::Record(of.id()))
        {
            if let Ok(&ty) = sigs.of(*field) {
                let owner = field.symbol();
                refines.extend(
                    signed
                        .asks_of_each(ty)
                        .into_iter()
                        .filter(|&r| shapes.refine_owner(r) == owner),
                );
            }
        }
        refines
    }
}

impl RefinedType for kind::Alias {
    fn own_refines(of: Declared<'_, Self>) -> BTreeSet<RefineId> {
        let signed = of.model.signed();
        let Ok(&ty) = signed.sigs().of(of.id()) else {
            return BTreeSet::new();
        };
        let shapes = signed.shapes();
        let owner = of.sym();
        signed
            .asks_of_each(ty)
            .into_iter()
            .filter(|&r| shapes.refine_owner(r) == owner)
            .collect()
    }
}

impl Declared<'_, kind::Record> {
    /// Whether this record layout carries `etc` (open fields).
    #[must_use]
    pub fn has_etc(&self) -> bool {
        let layout = LaidOut::found(self.model.signed().names().layouts(), self.id());
        layout
            .and_then(|res| res.as_ref().ok())
            .is_some_and(fair_names::layout::Layout::is_open)
    }
}

impl<'m> Declared<'m, kind::Const> {
    /// Whether this `const`'s value expression contains a `?` hole.
    #[must_use]
    pub fn has_hole(&self) -> bool {
        self.sound().is_some_and(|opened| opened.root().has_hole())
    }

    /// Whether this `const` states a free value (`∈ S [where P]`).
    #[must_use]
    pub fn is_free(&self) -> bool {
        matches!(
            self.sound().map(|opened| opened.root().form()),
            Some(Form::Undecided(fair_terms::Undecided::Among { .. }))
        )
    }

    /// Whether `answer` reads this `const`, directly or through the bodies it
    /// calls.
    fn is_read_by(&self, answer: fair_terms::TermRef<'m>) -> bool {
        let id = self.id();
        terms_read_by(self.model, answer)
            .into_iter()
            .any(|term| matches!(term.form(), Form::Atom(Atom::Const(found)) if found == id))
    }

    /// The value `via met_by` on this free `const` states, where it is valid.
    #[must_use]
    pub fn met_by(&self) -> Option<fair_terms::TermRef<'m>> {
        let (_, answer) = stated_answer_on(self)?;
        let gives = answer?;
        (self.is_free() && !self.is_read_by(gives)).then_some(gives)
    }

    /// The `via met_by` on this `const` that states no answer of it, and why.
    #[must_use]
    pub fn misanswered(&self) -> Option<(AttrRef<'m>, Misanswered)> {
        let (mark, answer) = stated_answer_on(self)?;
        let why = if !self.is_free() {
            if self.has_hole() {
                Misanswered::Unstated
            } else {
                Misanswered::Given
            }
        } else if self.is_read_by(answer?) {
            Misanswered::OfItself
        } else {
            return None;
        };
        Some((mark, why))
    }

    /// This `const` as a valued declaration where its body states a free set or
    /// bounded hole, so some value must meet what is stated of it.
    #[must_use]
    pub fn stated_value(self) -> Option<ValuedDecl<'m>> {
        is_undecided_limit(self.sound().map(|opened| opened.root())).then_some(ValuedDecl {
            model: self.model,
            of: Valued::Const(self.id()),
        })
    }
}

/// The `via met_by` attribute on `decl`, with its `answer` term where that reads.
fn stated_answer_on<'m, K: Kind>(
    decl: &Declared<'m, K>,
) -> Option<(AttrRef<'m>, Option<fair_terms::TermRef<'m>>)> {
    let (model, vocab) = (decl.model, decl.model.vocab());
    let mark = decl
        .attrs()
        .find(|attr| attr.record().id() == vocab.met_by)?;
    let answer = mark.gives(Declared::of(model, vocab.met_by_answer.symbol()));
    Some((mark, answer))
}

/// Every term in `answer` and in the bodies (and stated answers or rules of
/// open ones) of functions, ops, definitions, and `const`s it reads at any
/// depth.
fn terms_read_by<'m>(
    model: &'m Modelled,
    answer: fair_terms::TermRef<'m>,
) -> Vec<fair_terms::TermRef<'m>> {
    let sigs = model.signed().sigs();
    let bodies = model.bodies();
    let mut stack = vec![answer];
    let mut seen = BTreeSet::new();
    let mut all = Vec::new();
    while let Some(root) = stack.pop() {
        for term in root.descendants() {
            all.push(term);
            match term.form() {
                Form::Call(callee, ..) => {
                    let Some(by) = callee.read_by(sigs) else {
                        continue;
                    };
                    let sym = Sym::from(by);
                    if !seen.insert(sym) {
                        continue;
                    }
                    if let Some(callable) = by.callable() {
                        if let Some(opened) = bodies.sound(callable) {
                            stack.extend(opened.roots());
                        }
                        if model.is_open(callable) {
                            let decl = model.handle::<kind::CallableDecl>(callable);
                            if let Some((_, Some(gives))) = decl.stated_answer() {
                                stack.push(gives);
                            }
                        }
                    }
                    if model.is_left_open(sym) {
                        for (rule, _) in model.promised(by) {
                            if let Some(opened) = bodies.sound(rule) {
                                stack.extend(opened.roots());
                            }
                        }
                    }
                }
                Form::Atom(Atom::Const(konst)) => {
                    let sym = konst.symbol();
                    if !seen.insert(sym) {
                        continue;
                    }
                    if let Some(opened) = bodies.sound(Valued::Const(konst)) {
                        stack.push(opened.root());
                    }
                    let decl = model.handle::<kind::Const>(konst);
                    if let Some((_, Some(gives))) = stated_answer_on(&decl) {
                        stack.push(gives);
                    }
                }
                Form::Atom(Atom::Value(line)) => {
                    let sym = line.symbol();
                    if seen.insert(sym)
                        && let Some(opened) = bodies.sound(Valued::Line(line))
                    {
                        stack.push(opened.root());
                    }
                }
                _ => {}
            }
        }
    }
    all
}

/// Whether `answer` assumes any of `refines`, directly or through the bodies
/// it calls, by reading a state place, a free or hole `const`, or a call to a
/// function or op with no body whose type carries one of `refines`.
fn answer_assumes_refines(
    model: &Modelled,
    answer: fair_terms::TermRef<'_>,
    refines: &BTreeSet<RefineId>,
) -> bool {
    let signed = model.signed();
    let sigs = signed.sigs();
    let touches = |ty: TyId| signed.asks_of_each(ty).iter().any(|r| refines.contains(r));
    for term in terms_read_by(model, answer) {
        match term.form() {
            Form::Held(_) if touches(term.ty()) => return true,
            Form::Atom(Atom::Const(konst))
                if model.handle::<kind::Const>(konst).stated_value().is_some()
                    && touches(term.ty()) =>
            {
                return true;
            }
            Form::Call(callee, ..) => {
                let open = match callee.read_by(sigs) {
                    Some(ReadBy::Fn(id)) => model.is_open(Callable::Fn(id)),
                    Some(ReadBy::Method(id)) => model.is_open(Callable::Method(id)),
                    Some(ReadBy::Answer(id)) => model.is_open(Callable::Answer(id)),
                    Some(ReadBy::Op(_)) => true,
                    None => false,
                };
                if open && touches(term.ty()) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Collects every refinement (and record invariant) of the design that must
/// hold for a value of `ty` to exist, walking into sums and tuples so an empty
/// arm is caught too.
fn collect_valued_refines(
    ty: TyId,
    types: &Types,
    shapes: &Shapes,
    own: &BTreeMap<RefineId, TyId>,
    visited: &mut BTreeSet<TyId>,
    found: &mut BTreeMap<RefineId, TyId>,
) {
    if !visited.insert(ty) {
        return;
    }
    match types.kind(ty) {
        TyForm::Refined(refined) => {
            if own.contains_key(&refined.by) {
                found.entry(refined.by).or_insert(ty);
            }
            collect_valued_refines(refined.of, types, shapes, own, visited, found);
        }
        TyForm::Sum(sum) => {
            for &arm in &sum.0 {
                collect_valued_refines(arm, types, shapes, own, visited, found);
            }
        }
        TyForm::Tuple(tuple) => {
            for &item in &tuple.0 {
                collect_valued_refines(item, types, shapes, own, visited, found);
            }
        }
        TyForm::Record(rec) => {
            if let Some(inv) = shapes.invariant(rec.of)
                && let Some(&whole) = own.get(&inv)
            {
                found.entry(inv).or_insert(whole);
            }
        }
        TyForm::Base(_)
        | TyForm::Quantity(_)
        | TyForm::Opaque(_)
        | TyForm::Enum(_)
        | TyForm::Arm(_)
        | TyForm::None(_)
        | TyForm::Optional(_)
        | TyForm::Listed(_)
        | TyForm::Map(_)
        | TyForm::Param(_)
        | TyForm::Ref(_)
        | TyForm::Met(_)
        | TyForm::Var(_)
        | TyForm::Error(_) => {}
    }
}

/// Whether a body root states a free set or a bounded hole.
fn is_undecided_limit(root: Option<fair_terms::TermRef<'_>>) -> bool {
    let Some(Form::Undecided(undecided)) = root.map(fair_terms::TermRef::form) else {
        return false;
    };
    match undecided {
        fair_terms::Undecided::Hole { bound, .. } => bound.is_some(),
        fair_terms::Undecided::Among { .. } => true,
        fair_terms::Undecided::Extreme(_) => false,
    }
}

/// A valued declaration (`const` or field default) whose body states a free
/// set or a bounded hole.
#[derive(Clone, Copy)]
pub struct ValuedDecl<'m> {
    model: &'m Modelled,
    of: Valued,
}

impl std::fmt::Debug for ValuedDecl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ValuedDecl").field(&self.of).finish()
    }
}

impl PartialEq for ValuedDecl<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.of == other.of
    }
}

impl Eq for ValuedDecl<'_> {}

impl<'m> ValuedDecl<'m> {
    /// Its underlying valued key.
    #[must_use]
    pub const fn of(self) -> Valued {
        self.of
    }

    /// The node where this value is written: the declaration's node for a
    /// `const`, or the default expression's node for a field.
    #[must_use]
    pub fn at(self) -> Option<NodeRef> {
        self.declared().at().or_else(|| {
            self.model
                .bodies()
                .open(self.of)
                .ok()
                .flatten()
                .map(|opened| opened.root().at())
        })
    }

    /// The declaration itself.
    #[must_use]
    pub fn declared(self) -> Declared<'m, Any> {
        Declared::of(self.model, self.of.symbol())
    }

    /// How a message names it.
    #[must_use]
    pub fn said(self) -> CitedText<Cited> {
        CitedText::new().cite(self.declared().path())
    }

    /// The error its body holds, if elaboration failed.
    #[must_use]
    pub fn open_err(self) -> Option<&'m Reported> {
        self.model.bodies().open(self.of).err()
    }

    /// The elaborated root term of this value, where sound.
    fn root(self) -> Option<fair_terms::TermRef<'m>> {
        self.model
            .bodies()
            .open(self.of)
            .ok()
            .flatten()
            .map(|opened| opened.root())
    }

    /// Whether this value is a `?` hole rather than a free `const` (`∈`).
    #[must_use]
    pub fn is_hole(self) -> bool {
        matches!(
            self.root().map(fair_terms::TermRef::form),
            Some(Form::Undecided(fair_terms::Undecided::Hole { .. }))
        )
    }

    /// The `interim` value of a hole, where one is written.
    #[must_use]
    pub fn interim(self) -> Option<fair_terms::TermRef<'m>> {
        match self.root()?.form() {
            Form::Undecided(fair_terms::Undecided::Hole { interim, .. }) => interim,
            _ => None,
        }
    }

    /// The value `via met_by` states for this free `const`, where valid.
    #[must_use]
    pub fn met_by(self) -> Option<fair_terms::TermRef<'m>> {
        match self.of {
            Valued::Const(id) => self.model.handle::<kind::Const>(id).met_by(),
            Valued::Default(_) | Valued::Line(_) => None,
        }
    }

    /// Whether `via met_by` may be written on this declaration (and is not yet).
    #[must_use]
    pub fn can_state_an_answer(self) -> bool {
        match self.of {
            Valued::Const(id) => {
                let konst = self.model.handle::<kind::Const>(id);
                konst.is_free() && konst.met_by().is_none()
            }
            Valued::Default(_) | Valued::Line(_) => false,
        }
    }
}

/// A refinement written on a declaration's type or record invariant, asked
/// whether any value meets it.
#[derive(Clone, Copy)]
pub struct RefinedDecl<'m> {
    model: &'m Modelled,
    refine: RefineId,
    ty: TyId,
}

impl std::fmt::Debug for RefinedDecl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RefinedDecl").field(&self.refine).finish()
    }
}

impl PartialEq for RefinedDecl<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.refine == other.refine && self.ty == other.ty
    }
}

impl Eq for RefinedDecl<'_> {}

impl<'m> RefinedDecl<'m> {
    /// The refinement id.
    #[must_use]
    pub const fn refine(self) -> RefineId {
        self.refine
    }

    /// The type carrying this refinement.
    #[must_use]
    pub const fn ty(self) -> TyId {
        self.ty
    }

    /// The predicate node where this refinement is written.
    #[must_use]
    pub fn at(self) -> NodeRef {
        self.model.signed().shapes().refine_site(self.refine).0
    }

    /// The declaration on whose line this refinement is written.
    #[must_use]
    pub fn stated_by(self) -> Declared<'m, Any> {
        let sym = self.model.signed().shapes().refine_site(self.refine).2;
        Declared::of(self.model, sym)
    }

    /// How a message names the declaration that states this type.
    #[must_use]
    pub fn said(self) -> CitedText<Cited> {
        CitedText::new().cite(self.stated_by().path())
    }

    /// The error its predicate holds, if elaboration failed.
    #[must_use]
    pub fn open_err(self) -> Option<&'m Reported> {
        self.model.bodies().open(self.refine).err()
    }

    /// The declaration that may carry `via met_by` for this refinement: the
    /// `type` alias or `record` itself, or the `record` that owns a refined field.
    fn answered_on(self) -> Option<Sym> {
        let sym = self.stated_by().sym();
        if AliasId::of(sym).is_some() || RecordId::of(sym).is_some() {
            return Some(sym);
        }
        if let Some(field) = FieldId::of(sym) {
            let owner = self.model.signed().names().symbols().owner(field).symbol();
            if RecordId::of(owner).is_some() {
                return Some(owner);
            }
        }
        None
    }

    /// The value `via met_by` states for the `type` or `record` carrying this
    /// refinement, where valid.
    #[must_use]
    pub fn met_by(self) -> Option<fair_terms::TermRef<'m>> {
        let owner = self.answered_on()?;
        if let Some(alias) = AliasId::of(owner) {
            return self.model.handle::<kind::Alias>(alias).met_by();
        }
        if let Some(rec) = RecordId::of(owner) {
            return self.model.handle::<kind::Record>(rec).met_by();
        }
        None
    }

    /// Whether `via met_by` may be written on the `type` or `record` carrying
    /// this refinement (and is not yet).
    #[must_use]
    pub fn can_state_an_answer(self) -> bool {
        self.answered_on().is_some() && self.met_by().is_none()
    }

    /// Whether this refinement is written inline on a declaration that cannot
    /// carry `via met_by` itself (such as a parameter, `var`, or enum variant).
    #[must_use]
    pub fn is_inline(self) -> bool {
        self.answered_on().is_none()
    }
}

impl<'m> Declared<'m, kind::Provision> {
    /// Each op of the interface it provides, less those an included interface owns, with its answer to it.
    pub fn ops(
        &self,
    ) -> impl Iterator<Item = (Declared<'m, kind::Op>, Option<Declared<'m, kind::Answer>>)> + use<'m>
    {
        let model: &'m Modelled = self.model;
        let provision = self.id();
        let interface = (model.signed().sigs().of(provision).ok()).and_then(|sig| {
            InterfaceId::headed(model.signed().types().ty(sig.interface)).map(|(of, _)| of)
        });
        let ops = interface
            .and_then(|of| LaidOut::found(model.signed().names().layouts(), of))
            .and_then(|res| res.as_ref().ok());
        let symbols = model.signed().names().symbols();
        let found: Vec<_> = ops
            .into_iter()
            .flat_map(|ops| ops.members().iter().map(|one| one.member))
            // An included interface's op is defined under that interface's provision.
            .filter(|op| Some(symbols.owner(*op)) == interface)
            .map(|op| {
                let answer = model.signed().sigs().answer(provision, op);
                (
                    Declared::of(model, op.symbol()),
                    answer.map(|answer| Declared::of(model, answer.symbol())),
                )
            })
            .collect();
        found.into_iter()
    }
}

impl<'m> Declared<'m, kind::Op> {
    /// Each step of any machine, of the design and of std, that takes it: a transition on it, or the serving of it by its rules.
    pub fn takers(&self) -> impl Iterator<Item = super::handles::StepRef<'m>> + use<'m> {
        let model = self.model;
        let taken = model.flows().takers(crate::flow::FlowItem::Op(self.id()));
        taken.filter_map(move |(machine, step)| model.step_of(machine, step))
    }

    /// The places its line writes; none where its signature does not read.
    #[must_use]
    pub fn writes(&self) -> Option<ReachAt<'m>> {
        let sig = self.model.signed().sigs().of(self.id()).ok()?;
        let reach: Reach = sig.writes.iter().map(Place::of_op).collect();
        Some(ReachAt::owned(self.model, reach))
    }

    /// Whether any machine or rule of any component serves it.
    #[must_use]
    pub fn has_server(&self) -> bool {
        self.model.flows().has_server(self.id())
    }

    /// Whether a call of it changes a place; false where its signature does not read.
    #[must_use]
    pub fn changes(&self) -> bool {
        (self.model.signed().sigs().of(self.id())).is_ok_and(OpSig::writes)
    }

    /// Whether a step makes a call of it, since its line reads `this` or writes; false where
    /// its signature does not read.
    #[must_use]
    pub fn made(&self) -> bool {
        (self.model.signed().sigs().of(self.id())).is_ok_and(OpSig::made)
    }

    /// Each contract on it with its promise, the way a provision's ops are found.
    pub(crate) fn promises(&self) -> impl Iterator<Item = (Route<'m>, Promise)> + use<'m> {
        let model: &'m Modelled = self.model;
        let bodies = model.bodies();
        let found: Vec<_> = (model.promises().get(&ReadBy::Op(self.id())))
            .into_iter()
            .flatten()
            .filter_map(|promise| {
                let viewed = bodies.view(promise.rule)?;
                Some((bodies.route(viewed), *promise))
            })
            .collect();
        found.into_iter()
    }
}

impl<'m> Declared<'m, kind::Field> {
    /// The field's value in `value`, a record or a variant, where it has one.
    #[must_use]
    pub fn read(self, value: &EvalValue) -> Option<&EvalValue> {
        value.field(self.id())
    }

    /// This field's default as a valued declaration where it states a bounded
    /// hole, so some value must meet it.
    #[must_use]
    pub fn stated_value(self) -> Option<ValuedDecl<'m>> {
        is_undecided_limit(self.sound().map(|opened| opened.root())).then_some(ValuedDecl {
            model: self.model,
            of: Valued::Default(self.id()),
        })
    }
}

impl<'m> Declared<'m, kind::Effect> {
    /// Each var its `writes` names directly, with the node naming it.
    #[must_use]
    pub fn written_vars(&self) -> Vec<(Declared<'m, kind::Var>, NodeRef)> {
        let Some(opened) = self.sound() else {
            return Vec::new();
        };
        let mut vars = Vec::new();
        for term in opened.writes() {
            let Some(path) = term.place() else { continue };
            let Some(var) = self.model.place(&path).and_then(|place| place.var()) else {
                continue;
            };
            vars.push((var, term.at()));
        }
        vars
    }
}

impl<'m> Declared<'m, kind::Var> {
    /// The component it is declared in, none for a folder's.
    #[must_use]
    pub fn component(&self) -> Option<Declared<'m, kind::Component>> {
        let component = self
            .model
            .signed()
            .names()
            .symbols()
            .component_of(self.id())?;
        Some(Declared::of(self.model, component.symbol()))
    }
}

impl Declared<'_, kind::Fn> {
    /// Whether the check computes it, a function std gives.
    #[must_use]
    pub fn is_computed(&self) -> bool {
        self.model.vocab().computes(self.id())
    }

    /// Whether a `via law` attribute marks it.
    #[must_use]
    pub fn is_law(&self) -> bool {
        self.model.law_marked(self.id())
    }

    /// Each refinement its result's type asks; none where it gives no value.
    #[must_use]
    pub fn result_asks(&self) -> Vec<Ask> {
        let sig = self.model.signed().sigs().of(self.id()).ok();
        let result = sig.and_then(|sig| sig.result);
        result.map_or_else(Vec::new, |ty| self.model.signed().asks(ty))
    }
}

impl Declared<'_, kind::Fn> {
    /// Whether a contract each call assumes refines its result.
    #[must_use]
    pub fn result_refined(&self) -> bool {
        let model = self.model;
        let sig = model.signed().sigs().of(self.id()).ok();
        let result = sig.and_then(|sig| sig.result);
        result.is_some_and(|ty| model.signed().types().ty(ty).unrefined().id() != ty)
    }

    /// Whether this function's body is an unconstrained free choice `∈ T` that adds no
    /// constraint beyond its unrefined return type.
    #[must_use]
    pub fn is_unconstrained_free(&self) -> bool {
        if self.result_refined() {
            return false;
        }
        let Some(opened) = Declared::<kind::CallableDecl>::from(*self).sound() else {
            return false;
        };
        let Some(dom_ty) = opened.root().unconstrained_domain_ty() else {
            return false;
        };
        let types = self.model.signed().types();
        if types.ty(dom_ty).unrefined().id() != dom_ty {
            return false;
        }
        let result = self
            .model
            .signed()
            .sigs()
            .of(self.id())
            .ok()
            .and_then(|sig| sig.result);
        result.is_none_or(|res| dom_ty == res)
    }

    /// Whether this function's body is a degenerate boolean wrapper (constant truth,
    /// identity/negated parameter, or unreferenced parameter).
    #[must_use]
    pub fn is_degenerate(&self) -> bool {
        if self.is_law() || self.is_computed() || self.is_unconstrained_free() {
            return false;
        }
        let Ok(Some(opened)) = self.model.bodies().open(self.id()) else {
            return false;
        };
        let params = opened.params();
        let types = self.model.signed().types();
        let result_is_bool = matches!(
            types.kind(types.unrefined(opened.root().ty())),
            fair_types::kind::TyForm::Base(fair_types::kind::kinds::BaseOf(
                fair_types::kind::Base::Bool
            ))
        );
        let has_child_rules = Routine::of(self.id().symbol())
            .is_some_and(|r| self.model.rules_under().nontrivial_routines.contains(&r));
        opened
            .root()
            .is_degenerate_fn(&params, result_is_bool, !has_child_rules)
    }
    /// Whether this function is a detached boolean-flag truth table: a non-`pub`,
    /// standalone `fn` taking `>= 3` `bool` parameters and returning `bool` without
    /// taking any domain `record`, `enum`, `map`, `set`, or `list` parameter.
    #[must_use]
    pub fn is_detached_bool_table(&self) -> bool {
        fn is_domain_param_ty(types: &fair_types::kind::Types, ty: fair_types::kind::TyId) -> bool {
            let ty = types.unrefined(ty);
            match types.kind(ty) {
                fair_types::kind::TyForm::Record(_)
                | fair_types::kind::TyForm::Enum(_)
                | fair_types::kind::TyForm::Listed(_)
                | fair_types::kind::TyForm::Map(_)
                | fair_types::kind::TyForm::Opaque(_)
                | fair_types::kind::TyForm::Met(_) => true,
                fair_types::kind::TyForm::Optional(inner) => is_domain_param_ty(types, inner.0),
                fair_types::kind::TyForm::Sum(arms) => {
                    arms.0.iter().any(|&arm| is_domain_param_ty(types, arm))
                }
                fair_types::kind::TyForm::Tuple(elems) => {
                    elems.0.iter().any(|&el| is_domain_param_ty(types, el))
                }
                fair_types::kind::TyForm::Base(_)
                | fair_types::kind::TyForm::Quantity(_)
                | fair_types::kind::TyForm::Arm(_)
                | fair_types::kind::TyForm::None(_)
                | fair_types::kind::TyForm::Param(_)
                | fair_types::kind::TyForm::Refined(_)
                | fair_types::kind::TyForm::Ref(_)
                | fair_types::kind::TyForm::Var(_)
                | fair_types::kind::TyForm::Error(_) => false,
            }
        }
        if self.exported() || self.is_law() || self.is_computed() {
            return false;
        }
        let signed = self.model.signed();
        let types = signed.types();
        let sigs = signed.sigs();
        let Ok(sig) = sigs.of(self.id()) else {
            return false;
        };
        let is_bool_ty = |ty: fair_types::kind::TyId| {
            matches!(
                types.kind(types.unrefined(ty)),
                fair_types::kind::TyForm::Base(fair_types::kind::kinds::BaseOf(
                    fair_types::kind::Base::Bool
                ))
            )
        };
        let result_is_bool = match sig.result {
            Some(res) => is_bool_ty(res),
            None => match self.model.bodies().open(self.id()) {
                Ok(Some(opened)) => is_bool_ty(opened.root().ty()),
                Ok(None) => true,
                Err(_) => return false,
            },
        };
        if !result_is_bool {
            return false;
        }
        let mut bool_count = 0usize;
        for &param_id in &sig.params {
            let Ok(&param_ty) = sigs.of(param_id) else {
                return false;
            };
            if is_domain_param_ty(types, param_ty) {
                return false;
            }
            if is_bool_ty(param_ty) {
                bool_count += 1;
            }
        }
        bool_count >= 3
    }
}

impl<'m> Declared<'m, kind::Method> {
    /// Each var its `writes` names directly, with the node naming it.
    #[must_use]
    pub fn written_vars(&self) -> Vec<(Declared<'m, kind::Var>, NodeRef)> {
        let Some(opened) = Declared::<kind::DoerDecl>::from(*self).sound() else {
            return Vec::new();
        };
        let mut vars = Vec::new();
        for term in opened.writes() {
            let Some(path) = term.place() else { continue };
            let Some(var) = self.model.place(&path).and_then(|place| place.var()) else {
                continue;
            };
            vars.push((var, term.at()));
        }
        vars
    }

    /// Whether a contract each call assumes refines its result.
    #[must_use]
    pub fn result_refined(&self) -> bool {
        let model = self.model;
        let sig = model.signed().sigs().of(self.id()).ok();
        let result = sig.and_then(|sig| sig.result);
        result.is_some_and(|ty| model.signed().types().ty(ty).unrefined().id() != ty)
    }

    /// Whether this inherent op's body is an unconstrained free choice `∈ T` that adds no
    /// constraint beyond its unrefined return type.
    #[must_use]
    pub fn is_unconstrained_free(&self) -> bool {
        if self.result_refined() {
            return false;
        }
        let Some(opened) = Declared::<kind::CallableDecl>::from(*self).sound() else {
            return false;
        };
        let Some(dom_ty) = opened.root().unconstrained_domain_ty() else {
            return false;
        };
        let types = self.model.signed().types();
        if types.ty(dom_ty).unrefined().id() != dom_ty {
            return false;
        }
        let result = self
            .model
            .signed()
            .sigs()
            .of(self.id())
            .ok()
            .and_then(|sig| sig.result);
        result.is_none_or(|res| dom_ty == res)
    }

    /// Whether its frame states what it reads, writes or does.
    #[must_use]
    pub fn frames(&self) -> bool {
        Declared::<kind::DoerDecl>::from(*self)
            .view()
            .is_some_and(|viewed| {
                let parts = viewed.parts();
                !(parts.reads.is_empty() && parts.writes.is_empty() && parts.does.is_empty())
            })
    }

    /// Whether it takes a receiver and its frame writes and does nothing else: a step on its
    /// receiver alone.
    #[must_use]
    pub fn writes_only_receiver(&self) -> bool {
        let has_receiver =
            (self.model.signed().sigs().of(self.id())).is_ok_and(|sig| sig.has_receiver);
        has_receiver
            && Declared::<kind::DoerDecl>::from(*self)
                .view()
                .is_some_and(|viewed| {
                    let parts = viewed.parts();
                    parts.reads.is_empty() && parts.does.is_empty() && !parts.writes.is_empty()
                })
    }

    /// Whether its signature declares a stateful frame.
    #[must_use]
    pub fn is_framed(&self) -> bool {
        self.model
            .signed()
            .sigs()
            .of(self.id())
            .is_ok_and(|sig| sig.framed)
    }

    /// Whether this inherent op's body is a degenerate boolean wrapper (constant truth,
    /// identity/negated parameter, or unreferenced parameter).
    #[must_use]
    pub fn is_degenerate(&self) -> bool {
        if self.is_framed() || self.is_unconstrained_free() {
            return false;
        }
        let Ok(Some(opened)) = self.model.bodies().open(Callable::Method(self.id())) else {
            return false;
        };
        let params = opened.params();
        let types = self.model.signed().types();
        let result_is_bool = matches!(
            types.kind(types.unrefined(opened.root().ty())),
            fair_types::kind::TyForm::Base(fair_types::kind::kinds::BaseOf(
                fair_types::kind::Base::Bool
            ))
        );
        let has_child_rules = self
            .model
            .rules_under()
            .nontrivial_routines
            .contains(&Routine::Method(self.id()));
        opened
            .root()
            .is_degenerate_fn(&params, result_is_bool, !has_child_rules)
    }
}

impl Declared<'_, kind::CallableDecl> {
    /// How a message names it: a function by its path, a definition as the one its provider provides.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        self.id().said(self.model.signed().names().symbols())
    }

    /// Whether this callable's body contains a reflexive equality `x = x`.
    #[must_use]
    pub fn has_reflexive_eq(&self) -> bool {
        self.sound()
            .is_some_and(|opened| opened.root().has_reflexive_eq())
    }

    /// Whether this callable's body contains a tautological subexpression or constant branch condition.
    #[must_use]
    pub fn has_tautological_subexpr(&self) -> bool {
        self.sound()
            .is_some_and(|opened| opened.root().has_tautological_subexpr())
    }

    /// Whether this callable's body contains a pattern-matching expression where every arm
    /// folds to the exact same constant value.
    #[must_use]
    pub fn has_constant_output_match(&self) -> bool {
        self.sound()
            .is_some_and(|opened| opened.root().has_constant_output_match())
    }

    /// Whether this callable's body is an unconstrained free choice `∈ T` (for a function
    /// or an op answer).
    #[must_use]
    pub fn is_unconstrained_free(&self) -> bool {
        if let Some(f) = self.as_kind::<kind::Fn>() {
            return f.is_unconstrained_free();
        }
        if let Some(m) = self.as_kind::<kind::Method>() {
            return m.is_unconstrained_free();
        }
        let Some(opened) = self.sound() else {
            return false;
        };
        let Some(dom_ty) = opened.root().unconstrained_domain_ty() else {
            return false;
        };
        let types = self.model.signed().types();
        types.ty(dom_ty).unrefined().id() == dom_ty
    }
}

impl<'m> Declared<'m, kind::CallableDecl> {
    /// Whether no body gives what a call of it gives, and a limit or a rule under it
    /// says something of that. A rule that `may` hold says nothing a call can rest on.
    #[must_use]
    pub fn is_stated_alone(&self) -> bool {
        let mut promised = self.model.promised(ReadBy::from(self.id()));
        let is_ruled = promised.next().is_some();
        if self.view().is_none() {
            return is_ruled && self.model.is_open(self.id());
        }
        let form = self.sound().map(|opened| opened.root().form());
        let Some(fair_terms::Form::Undecided(undecided)) = form else {
            return false;
        };
        let is_limited = match undecided {
            fair_terms::Undecided::Hole { bound, .. } => bound.is_some(),
            fair_terms::Undecided::Among { .. } => true,
            fair_terms::Undecided::Extreme(_) => false,
        };
        is_limited || is_ruled
    }

    /// The answer `via met_by` on it states, over what a call of it takes: none where it
    /// carries none, one that does not read, or one that [`Self::misanswered`] is wrong of.
    #[must_use]
    pub fn met_by(&self) -> Option<StatedAnswer<'m>> {
        let (mark, answer) = self.stated_answer()?;
        let (params, gives) = (mark.body()?.params(), answer?);
        let stands = self.is_stated_alone() && !self.is_read_by(gives);
        stands.then_some(StatedAnswer { params, gives })
    }

    /// The `via met_by` on it, with the answer it states where that reads.
    fn stated_answer(&self) -> Option<(AttrRef<'m>, Option<fair_terms::TermRef<'m>>)> {
        let (model, vocab) = (self.model, self.model.vocab());
        let mark = (self.attrs()).find(|attr| attr.record().id() == vocab.met_by)?;
        let answer = mark.gives(Declared::of(model, vocab.met_by_answer.symbol()));
        Some((mark, answer))
    }

    /// Whether `answer` rests on it, by a call of it or by what is stated of what it calls,
    /// the answers stated of those among it.
    fn is_read_by(&self, answer: fair_terms::TermRef<'m>) -> bool {
        let mut next = vec![answer];
        let mut seen = BTreeSet::new();
        while let Some(answer) = next.pop() {
            let reads = self.model.given_reads([answer], true);
            if reads.contains(&self.sym()) {
                return true;
            }
            let new = reads.into_iter().filter(|of| seen.insert(*of));
            let new = new.filter_map(Callable::of);
            next.extend(new.filter_map(|of| {
                let of = self.model.handle::<kind::CallableDecl>(of);
                of.stated_answer()?.1
            }));
        }
        false
    }

    /// The `via met_by` on it that states no answer of it, and why.
    #[must_use]
    pub fn misanswered(&self) -> Option<(AttrRef<'m>, Misanswered)> {
        let (mark, answer) = self.stated_answer()?;
        let why = if !self.is_stated_alone() {
            if self.model.is_open(self.id()) {
                Misanswered::Unstated
            } else {
                Misanswered::Given
            }
        } else if self.is_read_by(answer?) {
            Misanswered::OfItself
        } else {
            return None;
        };
        Some((mark, why))
    }

    /// Each call its body makes, at any depth, with the node of the call,
    /// in the order written; none where its body does not read.
    #[must_use]
    pub fn written_calls(&self) -> Vec<(CalleeRef<'m>, NodeRef)> {
        let Some(opened) = self.sound() else {
            return Vec::new();
        };
        opened
            .root()
            .calls()
            .map(|call| (CalleeRef::of(self.model, call.callee), call.term.at()))
            .collect()
    }
}

impl<'m> Declared<'m, kind::DoerDecl> {
    /// A step's call of it.
    #[must_use]
    pub fn callee(&self) -> CalleeRef<'m> {
        CalleeRef::of(self.model, Callee::from(self.id()))
    }

    /// Each call its `do` list, or its rules where it has none, make and each
    /// place its rules prime, checked in one walk per rule against its declared
    /// `writes` frame. A call a rule reads and does not make is left out, and a
    /// call with no site yields no entry. Empty where its body fails or it has
    /// no line.
    #[must_use]
    pub fn frame_writes(&self) -> DoerWrites<'m> {
        use crate::model::HasMachines as _;
        let empty = DoerWrites {
            calls: Vec::new(),
            primed: Vec::new(),
        };
        // An effect with no line of its own that names a place or a call has no body, and its rules call still.
        if self.view().is_none() && self.rules().next().is_none() {
            return empty;
        }
        let Some(home) = self.at() else {
            return empty;
        };
        let Some(frame) = self.callee().declared_writes() else {
            return empty;
        };
        let doer = Place::doer();
        let mut calls = Vec::new();
        match self.open() {
            Ok(Some(opened)) => {
                calls.extend(opened.calls().map(|call| (call, home)));
            }
            Ok(None) => {}
            Err(_) => return empty,
        }
        let mut primed = Vec::new();
        let lists_calls = self.model.lists_calls(self.id());
        for rule in self.rules() {
            let (Some(opened), Some(at)) = (rule.sound(), rule.at()) else {
                continue;
            };
            for term in opened.when().into_iter().chain([opened.then()]) {
                let (rule_calls, rule_primed) = term.step_effects(self.model.signed());
                if !lists_calls {
                    calls.extend(rule_calls.into_iter().map(|call| (call, at)));
                }
                for place_ref in rule_primed {
                    if let Some(place) = Place::of(&place_ref, &doer)
                        && frame.raw().frame(&place).kept()
                    {
                        primed.push(PrimeOutsideFrame {
                            rule: at,
                            at: place_ref.at,
                            place: PlaceAt::new(self.model, place),
                        });
                    }
                }
            }
        }
        let owner = self.sym();
        let mut made = Vec::new();
        for (call, line) in calls {
            let callee = CalleeRef::of(self.model, call.callee);
            let Some(site) = super::effects::Site::of(self.model, (owner, &doer), call) else {
                continue;
            };
            let carried = site.carry(self.model.signature(call.callee).writes(), true);
            let unframed = (carried.places().into_iter().flatten())
                .filter(|place| frame.raw().frame(place).kept())
                .cloned()
                .collect();
            made.push(CallOutsideFrame {
                callee,
                at: call.term.at(),
                line,
                unframed,
            });
        }
        DoerWrites {
            calls: made,
            primed,
        }
    }

    /// Each call that a rule of it says is made and no call of its `do` list
    /// makes, at any depth: the rule's node, what it calls and the call's node.
    /// None where it has no such list.
    #[must_use]
    pub fn unlisted_calls(&self) -> Vec<(NodeRef, CalleeRef<'m>, NodeRef)> {
        let model = self.model;
        if !model.lists_calls(self.id()) {
            return Vec::new();
        }
        let listed = model.calls_within(self.callee().callee);
        let mut unlisted = Vec::new();
        for rule in self.rules() {
            let (Some(opened), Some(at)) = (rule.sound(), rule.at()) else {
                continue;
            };
            for term in opened.when().into_iter().chain([opened.then()]) {
                let calls = term.step_effects(model.signed()).0.into_iter();
                let missing = calls.filter(|call| !listed.contains(&call.callee));
                unlisted.extend(
                    missing.map(|call| (at, CalleeRef::of(model, call.callee), call.term.at())),
                );
            }
        }
        unlisted
    }

    /// Each place its own `writes` names that neither its rules state nor any
    /// call it makes writes. Empty where it has no `writes`, its body fails to
    /// open, or it has no modelled footprint.
    #[must_use]
    pub fn unstated_writes(&self) -> Vec<(NodeRef, PlaceAt<'m>)> {
        let Some(opened) = self.sound() else {
            return Vec::new();
        };
        if opened.parts.writes.is_empty() || self.rules().any(|rule| rule.open().is_err()) {
            return Vec::new();
        }
        let Some(footprint) = self
            .model
            .model()
            .effects
            .try_signature(self.callee().callee)
        else {
            return Vec::new();
        };
        let (stated, by_calls, doer) =
            (footprint.stated(), footprint.callee_writes(), Place::doer());
        let mut missing = Vec::new();
        for term in opened.writes() {
            let Some(place) = super::effects::named_place(term, &doer) else {
                continue;
            };
            if !stated.touches(|one| one.meets(&place))
                && !by_calls.touches(|one| one.meets(&place))
            {
                missing.push((term.at(), PlaceAt::new(self.model, place)));
            }
        }
        missing
    }

    /// The design's own rules that stand under it as an effect or a
    /// definition with a frame, in the order declared.
    pub fn rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        let model = self.model;
        let rules = model.rules_under().by_doer.get(&self.id());
        rules
            .into_iter()
            .flatten()
            .map(move |id| Declared::of(model, Sym::from(*id)))
    }
}

impl<'m> Declared<'m, kind::Machine> {
    /// The rules that stand on it where the checks of steps and runs ask
    /// them, in the order declared.
    pub fn rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        let model = self.model;
        let rules = model.rules_under().by_machine.get(&self.id());
        (rules.into_iter().flatten()).map(move |id| Declared::of(model, Sym::from(*id)))
    }
}

impl Declared<'_, kind::RoutineDecl> {
    /// How a message names it: a definition as the one its provider provides,
    /// and any other by its path.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        match Callable::of(self.sym) {
            Some(of) => of.said(self.model.signed().names().symbols()),
            None => CitedText::new().cite(self.path()),
        }
    }

    /// Whether some rule of the design's own stands under it, as a
    /// function or definition or as an effect or definition with a frame.
    #[must_use]
    pub fn ruled(&self) -> bool {
        let routine = Routine::of(self.sym);
        routine.is_some_and(|routine| self.model.rules_under().routines.contains(&routine))
    }

    /// Whether some non-tautological rule of the design's own stands under it.
    #[must_use]
    pub fn has_nontrivial_rule(&self) -> bool {
        let routine = Routine::of(self.sym);
        routine.is_some_and(|routine| {
            self.model
                .rules_under()
                .nontrivial_routines
                .contains(&routine)
        })
    }
}

/// Peels implicit narrowing and coercions from `term`.
fn peel_term(mut term: fair_terms::TermRef<'_>) -> fair_terms::TermRef<'_> {
    while let Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) = term.form() {
        term = inner;
    }
    term
}

/// Collects the types of values `term` can produce, recursing into `match` arms.
pub(super) fn collect_term_tys(term: fair_terms::TermRef<'_>, out: &mut Vec<TyId>) {
    let term = peel_term(term);
    if let Form::Match(_, arms) = term.form() {
        for arm in arms {
            collect_term_tys(arm.value, out);
        }
    } else {
        out.push(term.ty());
    }
}

/// The design's own rules by the routine each stands under, as its callable
/// and as its doer, and by the machine each stands on: the rules with a view,
/// built on the first ask.
#[derive(Debug)]
pub(crate) struct RulesUnder {
    /// Each routine some rule stands under, as callable or as doer.
    pub(crate) routines: BTreeSet<Routine>,
    /// Each routine some non-tautological rule stands under.
    pub(crate) nontrivial_routines: BTreeSet<Routine>,
    /// The rules under each doer, in the order declared.
    pub(crate) by_doer: BTreeMap<Doer, Vec<RuleId>>,
    /// The rules [`Declared::machine`] gives each machine, in the order declared.
    by_machine: BTreeMap<MachineId, Vec<RuleId>>,
}

impl<'m> Declared<'m, kind::Effect> {
    /// Whether its body states a frame: what it reads, writes or does.
    #[must_use]
    pub fn frames(&self) -> bool {
        self.view().is_some_and(|viewed| {
            let parts = viewed.parts();
            !(parts.reads.is_empty() && parts.writes.is_empty() && parts.does.is_empty())
        })
    }

    /// Whether its signature gives a result; none where the signature does not read.
    #[must_use]
    pub fn gives(&self) -> Option<bool> {
        let sig = self.model.signed().sigs().of(self.id()).ok()?;
        Some(sig.result.is_some())
    }

    /// Checks what this effect reads before the step against its declared
    /// `reads` (and `writes`) list. Empty where it declares no `reads`, has
    /// neither rules nor a `do` list, or its body fails to open.
    #[must_use]
    pub fn frame_reads(&self) -> Vec<ReadFinding<'m>> {
        let (Some(home), Ok(Some(opened))) = (self.at(), self.open()) else {
            return Vec::new();
        };
        let doer_decl = Declared::<kind::DoerDecl>::from(*self);
        let rules: Vec<_> = doer_decl.rules().collect();
        let lists_calls = !opened.parts.does.is_empty();
        if opened.parts.reads.is_empty() || (!lists_calls && rules.is_empty()) {
            return Vec::new();
        }
        let (model, doer, now) = (self.model, Place::doer(), self.model.vocab().now);
        let mut allowed = doer_decl
            .callee()
            .declared_writes()
            .map_or(Reach::NOTHING, |w| w.raw().clone());
        let mut listed = Vec::new();
        for term in opened.reads() {
            match super::effects::named_place(term, &doer) {
                Some(place) => {
                    allowed.add(place.clone());
                    listed.push((place, term.at()));
                }
                None => _ = allowed.everything(super::place::ReachesAll::not_a_place(term.at())),
            }
        }
        let mut state = ReadsCheck {
            model,
            allowed,
            now,
            actual: Reach::NOTHING,
            findings: Vec::new(),
        };
        state.check_does(self.sym(), home, &doer, &opened);
        state.check_rules(&rules, lists_calls, &doer);
        if let Some(read_places) = state.actual.places() {
            for (place, at) in listed {
                let is_read = read_places
                    .iter()
                    .any(|read| !read.root().is_var(now) && place.meets(read));
                if !is_read {
                    state.findings.push(ReadFinding::Unused {
                        effect: home,
                        at,
                        place: PlaceAt::new(model, place),
                    });
                }
            }
        }
        state.findings
    }
}

struct ReadsCheck<'m> {
    model: &'m Modelled,
    allowed: Reach,
    now: fair_names::symbols::VarId,
    actual: Reach,
    findings: Vec<ReadFinding<'m>>,
}

impl<'m> ReadsCheck<'m> {
    fn carry(&self, site: &super::effects::Site) -> Reach {
        let reach = self
            .model
            .named_reads(site.callee())
            .unwrap_or_else(|| self.model.footprint(site.callee()).reads());
        site.carry(reach, false)
    }

    fn record(&mut self, reach: Reach, make: impl Fn(PlaceAt<'m>) -> ReadFinding<'m>) {
        for place in reach.places().into_iter().flatten() {
            if !place.root().given_by_call()
                && !place.root().is_var(self.now)
                && self.allowed.frame(place).kept()
            {
                self.findings
                    .push(make(PlaceAt::new(self.model, place.clone())));
            }
        }
        self.actual.join(reach);
    }

    fn check_does(
        &mut self,
        owner: Sym,
        home: NodeRef,
        doer: &Place,
        opened: &Opened<'m, EffectParts>,
    ) {
        for entry in &opened.parts.does {
            let Some(term) = entry.call() else {
                self.actual
                    .everything(super::place::ReachesAll::unwind(owner));
                continue;
            };
            let Some(call) = opened.terms.term(term).as_call() else {
                self.actual
                    .everything(super::place::ReachesAll::failed(owner));
                continue;
            };
            let (mut arg_reads, arg_sites, call_site) =
                super::effects::named_call(self.model, (owner, doer), call);
            for site in &arg_sites {
                arg_reads.join(self.carry(site));
            }
            let (callee, at) = (CalleeRef::of(self.model, call.callee), call.term.at());
            self.record(arg_reads, |place| ReadFinding::Argument {
                line: home,
                at,
                callee,
                place,
            });
            if let Some(site) = call_site {
                self.record(self.carry(&site), |place| ReadFinding::Call {
                    line: home,
                    at: site.at(),
                    callee,
                    place,
                });
            }
        }
    }

    fn check_rules(&mut self, rules: &[Declared<'m, kind::Rule>], lists_calls: bool, doer: &Place) {
        let signed = self.model.signed();
        for rule in rules {
            let Some(rule_node) = rule.at() else { continue };
            let Some(sound) = rule.sound() else {
                self.actual
                    .everything(super::place::ReachesAll::failed(rule.sym()));
                continue;
            };
            let terms: Vec<_> = sound.when().into_iter().chain([sound.then()]).collect();
            let made_nodes: BTreeSet<NodeRef> = if lists_calls {
                BTreeSet::new()
            } else {
                terms
                    .iter()
                    .flat_map(|t| t.step_effects(signed).0)
                    .map(|c| c.term.at())
                    .collect()
            };
            let (mut rule_reads, sites) =
                super::effects::named_terms(self.model, (rule.sym(), doer), terms);
            for site in sites {
                if !site.callee().makes_step() {
                    rule_reads.join(self.carry(&site));
                } else if !lists_calls && made_nodes.contains(&site.at()) {
                    let callee = CalleeRef::of(self.model, site.callee());
                    self.record(self.carry(&site), |place| ReadFinding::Call {
                        line: rule_node,
                        at: site.at(),
                        callee,
                        place,
                    });
                }
            }
            self.record(rule_reads, |place| ReadFinding::Rule {
                rule: rule_node,
                place,
            });
        }
    }
}

impl<'m> Declared<'m, kind::Rule> {
    /// What the rule rests on, where its body is present and its `by` read cleanly.
    #[must_use]
    pub fn warrant(&self) -> Option<fair_names::language::Warrant> {
        self.view()?.parts().parts.warrant().ok()
    }

    /// Whether the rule reads any state place directly or through a called function body.
    #[must_use]
    pub fn reads_state(&self) -> bool {
        let Some(contract) = self.sound() else {
            return false;
        };
        let mut terms: Vec<fair_terms::TermRef<'_>> = contract
            .when()
            .into_iter()
            .chain([contract.then()])
            .collect();
        let mut seen = BTreeSet::new();
        while let Some(term) = terms.pop() {
            if term.reads_state() {
                return true;
            }
            for call in term.calls() {
                let Some(callable) = call.callee.callable() else {
                    continue;
                };
                if seen.insert(callable)
                    && let Ok(Some(body)) = self.model.bodies().open(callable)
                {
                    terms.extend(body.roots());
                }
            }
        }
        false
    }

    /// The events or ops named in the rule's `on` / `when` occasion list.
    #[must_use]
    pub fn on_events(&self) -> Vec<Declared<'m, Any>> {
        self.view().map_or_default(|viewed| {
            viewed
                .parts()
                .parts
                .on
                .iter()
                .map(|on| Declared::of(self.model, on.occasion.symbol()))
                .collect()
        })
    }

    /// Those of [`Self::on_events`] that a transition may take: each but a
    /// lifespan end or cut event.
    #[must_use]
    pub fn on_taken(&self) -> Vec<Declared<'m, Any>> {
        let happens = |on: &Declared<'m, Any>| {
            VariantId::of(on.sym()).is_some_and(|on| self.model.is_lifespan_event(on))
        };
        let mut named = self.on_events();
        named.retain(|on| !happens(on));
        named
    }

    /// The machine or the component it stands under, whose steps it is of: none
    /// for one of each machine's.
    #[must_use]
    pub fn steps_of(&self) -> Option<Declared<'m, Any>> {
        let symbols = self.model.signed().names().symbols();
        let machine = self.machine().map(|of| of.sym());
        let component = || Some(symbols.component_of(self.sym())?.symbol());
        Some(Declared::of(self.model, machine.or_else(component)?))
    }

    /// Whether an error, which is told as itself, leaves unknown what a step it may
    /// be of does: the machine has no model, or the step rests on one.
    #[must_use]
    pub fn has_step_on_error(&self) -> bool {
        let symbols = self.model.signed().names().symbols();
        let of = self.steps_of().map(|of| of.sym());
        let is_in = |machine: MachineId| {
            let home = symbols.component_of(machine).map(Group::symbol);
            of.is_none_or(|of| of == machine.symbol() || Some(of) == home)
        };
        (self.model.declared::<kind::Machine>()).any(|machine| match machine.model() {
            Some(Ok(of)) => of.held_when(self.id()).is_some() && of.has_step_on_error(),
            Some(Err(_)) => is_in(machine.id()),
            None => false,
        })
    }

    /// Whether a step it is of takes the instance out of its machine.
    #[must_use]
    pub fn is_of_an_exit(&self) -> bool {
        let machines = self.model.declared::<kind::Machine>();
        (machines.filter_map(|machine| machine.model()?.ok()))
            .flat_map(|of| of.steps())
            .any(|step| step.exits() && step.is_across(self.id()))
    }

    /// Whether this rule has strength `must`.
    #[must_use]
    pub fn is_must(&self) -> bool {
        self.view().is_some_and(|viewed| {
            viewed
                .parts()
                .parts
                .grade
                .breaks()
                .is_some_and(|w| fair_base::Severity::from(w) == fair_base::Severity::ERROR)
        })
    }

    /// Whether it stands across the design, under no function, op, definition,
    /// effect or machine.
    #[must_use]
    pub fn stands_alone(&self) -> bool {
        self.view()
            .is_some_and(|viewed| viewed.parts().parts.stands().in_design())
    }

    /// Each function and op of the design whose value the rule reads that
    /// no body of the design gives, directly or through the bodies it
    /// calls: one with no body, or whose body leaves its value open.
    #[must_use]
    pub fn reads_open(&self) -> Vec<Declared<'m, Any>> {
        let Some(rule) = self.sound() else {
            return Vec::new();
        };
        self.model
            .open_reads(rule.when().into_iter().chain([rule.then()]))
    }

    /// Its body, where it is a law of the design that states what no body
    /// gives: it stands alone, it names no place and calls nothing whose value
    /// rests on one that a step may change, and it calls a function or an op
    /// with no body itself. Every reader of such an op is given it, as
    /// a law. None for any other rule: one that reaches such an op through a
    /// body claims what follows from what is stated of the op.
    #[must_use]
    pub fn stated_law(&self) -> Option<crate::term::Contract<'m>> {
        let route = self.route()?;
        let (contract, _) = route.asked().ok()?;
        let said = || contract.when().into_iter().chain([contract.then()]);
        let of_a_state = said().any(fair_terms::TermRef::reads_state)
            || self.model.is_held(self.id()) && self.model.rest_on_a_place(said());
        let open = self.stands_alone() && !of_a_state && !route.over_run();
        (open && self.model.calls_open(contract)).then_some(contract)
    }

    /// Its body, where every goal that reads what no body gives is given it:
    /// it is a stated law, or a fact of the outside world, which may
    /// say what a function of std gives too.
    #[must_use]
    pub fn given_law(&self) -> Option<crate::term::Contract<'m>> {
        if let Some(contract) = self.stated_law() {
            return Some(contract);
        }
        let route = self.route()?;
        let contract = route.assumed()?;
        let stepped = (contract.when().into_iter().chain([contract.then()]))
            .any(fair_terms::TermRef::reads_state);
        let said = self.stands_alone() && !stepped && !route.over_run();
        (said && !self.says_of().is_empty()).then_some(contract)
    }

    /// Whether it is a fact of the outside world, one that names its source.
    #[must_use]
    pub fn is_assumed(&self) -> bool {
        self.route().is_some_and(|route| route.assumed().is_some())
    }

    /// Whether it says something of what the design leaves to others: what an op or
    /// a step does, a function, an op or a const with no body, std's too, or what
    /// a component that `is_outside` holds. True of one whose body is an error.
    #[must_use]
    pub fn says_of_outside(
        &self,
        is_outside: impl Fn(Declared<'m, kind::Component>) -> bool,
    ) -> bool {
        let Some(rule) = self.sound() else {
            return true;
        };
        let parts = &rule.parts.parts;
        let under = (parts.callable()).is_some_and(|under| self.model.is_open(under));
        if parts.doer().is_some() || parts.names_steps() || under {
            return true;
        }
        let terms = || rule.when().into_iter().chain([rule.then()]);
        if !self.model.given_reads(terms(), true).is_empty() {
            return true;
        }
        let symbols = self.model.signed().names().symbols();
        let is_held_outside = |place: StatePlace| {
            let component = symbols.component_of(place.symbol());
            component.is_some_and(|of| is_outside(Declared::of(self.model, of.symbol())))
        };
        let mut terms = terms().flat_map(fair_terms::TermRef::descendants);
        terms.any(|term| match term.form() {
            Form::Held(place)
            | Form::Primed(fair_terms::Place {
                root: PlaceRoot::Held(place),
                ..
            }) => is_held_outside(place),
            Form::Atom(Atom::Const(of)) => Declared::<kind::Const>::of(self.model, of.symbol())
                .view()
                .is_none(),
            _ => false,
        })
    }

    /// Each function and op no body gives that it says something of, where
    /// goals are given it: std's too, for a fact of the outside world.
    #[must_use]
    pub fn says_of(&self) -> BTreeSet<Sym> {
        let Some(rule) = self.sound() else {
            return BTreeSet::new();
        };
        let terms = rule.when().into_iter().chain([rule.then()]);
        self.model.given_reads(terms, self.is_assumed())
    }

    /// Whether `via holds_by` names it somewhere.
    #[must_use]
    pub fn is_a_reason(&self) -> bool {
        self.model.reasons().contains(&self.id())
    }

    /// Whether it or the function it is under reads an op of an interface, at any
    /// depth.
    #[must_use]
    pub fn reads_an_interface(&self) -> bool {
        self.model.calls_an_interface(self.called())
    }

    /// What it calls, with the function it is under: nothing where it does not read.
    pub(super) fn called(&self) -> Vec<Callee> {
        let Some(rule) = self.sound() else {
            return Vec::new();
        };
        let written = (rule.when().into_iter().chain([rule.then()]))
            .flat_map(fair_terms::TermRef::calls)
            .map(|call| call.callee);
        let under = (self.callable()).and_then(|under| Callable::of(under.sym()));
        written.chain(under.map(Callee::from)).collect()
    }

    /// Whether it is part of the contract of an interface's op.
    fn is_promised(&self) -> bool {
        self.route().is_some_and(|route| {
            let promises = route.promises();
            (promises.iter()).any(|promise| matches!(promise.of, ReadBy::Op(_)))
        })
    }

    /// Whether this rule has strength `may` (permissive, never required or asked).
    #[must_use]
    pub fn is_may(&self) -> bool {
        self.view()
            .is_some_and(|viewed| viewed.parts().parts.grade.breaks().is_none())
    }

    /// Types this rule's `then` states for `answer` (`:=` or `:∈`). Returns
    /// `None` when the rule fails to open or speaks of `answer` without
    /// stating it whole (a field write, `=`, `is`, or another constraint).
    #[must_use]
    pub fn stated_answers(&self) -> Option<Vec<TyId>> {
        let contract = self.sound()?;
        let mut out = Vec::new();
        let Some(answer) = contract.answering().answer else {
            return Some(out);
        };
        for one in contract.then().descendants() {
            let Some((left, becomes)) = one.outcome() else {
                continue;
            };
            if peel_term(left).is_read_of(answer) {
                match becomes {
                    fair_terms::Becomes::Value(val) => collect_term_tys(val, &mut out),
                    fair_terms::Becomes::Any(ty) => out.push(ty),
                }
            } else if left.descendants().into_iter().any(|d| d.is_read_of(answer)) {
                return None;
            }
        }
        if out.is_empty()
            && (contract.when().into_iter().chain([contract.then()]))
                .flat_map(fair_terms::TermRef::descendants)
                .any(|d| d.is_read_of(answer))
        {
            return None;
        }
        Some(out)
    }

    /// Whether it is of the contract of `op`, which says the same of each call whoever serves
    /// it. One that reads what a step holds, makes a call of anything but the value it is on,
    /// or is a component's or a machine's, is of what serves the op.
    pub(super) fn is_of_contract(&self, op: OpId) -> bool {
        self.view()
            .is_some_and(|viewed| super::effects::is_contract_rule(self.model, viewed, op))
    }

    /// The events or ops of the rule's occasion that it holds on with no
    /// guard: none where its `when` carries a condition, and none it
    /// matches with a pattern of the event's fields.
    #[must_use]
    pub fn unguarded_events(&self) -> Vec<Declared<'m, Any>> {
        self.view().map_or_default(|viewed| {
            let parts = &viewed.parts().parts;
            let unguarded = parts.when.is_none().then_some(&parts.on[..]);
            (unguarded.into_iter().flatten())
                .filter(|on| on.fields.is_none())
                .map(|on| Declared::of(self.model, on.occasion.symbol()))
                .collect()
        })
    }

    /// Whether this rule's `then` clause is a trivial tautology (`true`, `x = x`, etc.).
    #[must_use]
    pub fn is_tautology(&self) -> bool {
        self.sound()
            .is_some_and(|opened| opened.then().is_tautology())
    }

    /// Whether this rule's `when` or `then` clause contains a reflexive equality `x = x`.
    #[must_use]
    pub fn has_reflexive_eq(&self) -> bool {
        self.sound().is_some_and(|opened| {
            opened
                .when()
                .is_some_and(fair_terms::TermRef::has_reflexive_eq)
                || opened.then().has_reflexive_eq()
        })
    }

    /// Whether this rule's `when` or `then` clause contains a tautological subexpression
    /// or trivially constant branch condition.
    #[must_use]
    pub fn has_tautological_subexpr(&self) -> bool {
        self.sound().is_some_and(|opened| {
            opened
                .when()
                .is_some_and(|w| w.is_constant_guard() || w.has_tautological_subexpr())
                || opened.then().has_tautological_subexpr()
        })
    }

    /// Whether this rule is a `must` rule whose `when` and `then` clauses reduce to ground
    /// literal calls with zero domain-collection, record, state, machine, const, or meaningfully
    /// used variable expressions.
    #[must_use]
    pub fn is_literal_only(&self) -> bool {
        if !self.is_must() {
            return false;
        }
        if self.machine().is_some()
            || self.callable().is_some()
            || self.doer().is_some()
            || !self.on_events().is_empty()
            || self.route().is_some_and(|r| r.over_model())
        {
            return false;
        }
        let Some(opened) = self.sound() else {
            return false;
        };
        let (when_call, when_domain) = opened
            .when()
            .map_or((false, false), fair_terms::TermRef::literal_rule_parts);
        if when_domain {
            return false;
        }
        let (then_call, then_domain) = opened.then().literal_rule_parts();
        (when_call || then_call) && !then_domain
    }

    /// Its route, where it is one of the model's own.
    #[must_use]
    pub fn route(&self) -> Option<Route<'m>> {
        Some(self.model.bodies().route(self.view()?))
    }

    /// The function or definition it stands under.
    #[must_use]
    pub fn callable(&self) -> Option<Declared<'m, kind::CallableDecl>> {
        let callable = self.view()?.parts().parts.callable()?;
        Some(Declared::of(self.model, callable.symbol()))
    }

    /// The effect or definition with a frame it stands under.
    #[must_use]
    pub(crate) fn doer(&self) -> Option<Declared<'m, kind::DoerDecl>> {
        let doer = self.view()?.parts().parts.doer()?;
        Some(Declared::of(self.model, doer.symbol()))
    }

    /// The machine it stands on where the checks of steps and runs ask it.
    #[must_use]
    pub fn machine(&self) -> Option<Declared<'m, kind::Machine>> {
        let machine = self.route()?.machine()?;
        Some(Declared::of(self.model, machine.symbol()))
    }

    /// The head of its `then` that ranges over a record's declared
    /// values, where the model check decides it for each. None for any
    /// other rule or an unsound one.
    #[must_use]
    pub fn ranged(&self) -> Option<DeclaredRange<'m>> {
        self.route()?.ranged(self.id(), self.model)
    }

    /// The places `term` inside this rule reads, with `doer` as its machine's
    /// instance (or bare doer).
    #[must_use]
    pub fn reads_term(&self, term: TermRef<'m>) -> Reach {
        let doer = self
            .machine()
            .map_or_else(Place::doer, |m| Place::instance(self.model, m.id()));
        let effects = &self.model.model().effects;
        let reads = effects.reads_of(self.model, (self.id().symbol(), &doer), [term]);
        if reads.places().is_none() && effects.name_no_place(self.model, vec![term]) {
            return Reach::NOTHING;
        }
        reads
    }

    /// It under the function or definition whose every input the function
    /// check asks it of.
    #[must_use]
    pub fn for_inputs(&self) -> Option<Under<'m>> {
        let function = self.route()?.for_inputs()?;
        Some(Under {
            rule: *self,
            function,
        })
    }
}

impl<'m> Graded<'m> for Declared<'m, kind::Rule> {
    fn rule(&self) -> Declared<'m, kind::Rule> {
        *self
    }
}

/// A rule under a function or a definition, asked for every input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Under<'m> {
    rule: Declared<'m, kind::Rule>,
    function: Callable,
}

impl<'m> Graded<'m> for Under<'m> {
    fn rule(&self) -> Declared<'m, kind::Rule> {
        self.rule
    }
}

impl<'m> Under<'m> {
    /// The function or definition it stands under.
    #[must_use]
    pub fn function(&self) -> Declared<'m, kind::CallableDecl> {
        Declared::of(self.rule.model, self.function.symbol())
    }

    /// Whether each call of what it stands under assumes it as a contract,
    /// which the checker asks where the call is made, since what it stands
    /// under has no body.
    #[must_use]
    pub fn is_contract(&self) -> bool {
        (self.rule.route()).is_some_and(|route| {
            route.asked().is_ok() && !self.rule.model.bodies().gives_by_body(self.function)
        })
    }
}

/// A rule on the op a definition answers, asked of the definition.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Promised<'m> {
    answer: Declared<'m, kind::Answer>,
    promise: Promise,
}

impl<'m> Graded<'m> for Promised<'m> {
    fn rule(&self) -> Declared<'m, kind::Rule> {
        self.promise.rule(self.answer.model)
    }
}

impl<'m> Promised<'m> {
    /// The definition it is asked of.
    #[must_use]
    pub fn definition(&self) -> Declared<'m, kind::CallableDecl> {
        Declared::<kind::CallableDecl>::from(self.answer)
    }

    /// The definition it is asked of, as an answer handle.
    #[must_use]
    pub const fn answer(&self) -> Declared<'m, kind::Answer> {
        self.answer
    }

    /// The op the definition defines, where the op writes: the rule is
    /// then asked across a call of the definition, as a step of its own.
    #[must_use]
    pub fn stepped(&self) -> Option<OpId> {
        (self.answer.model.signed().sigs()).stepped_op(self.answer.id())
    }
}

/// What a call calls: a function, what a step makes, or an op's answer on a value. One
/// declaration may be called several ways, so it holds the callee, not the declaration.
#[derive(Clone, Copy, Debug)]
pub struct CalleeRef<'m> {
    pub(crate) model: &'m Modelled,
    pub(crate) callee: Callee,
}

impl PartialEq for CalleeRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.model, other.model) && self.callee == other.callee
    }
}

/// One mismatch between an effect's `reads` list and what it reads before the step.
#[derive(Clone, Debug)]
pub enum ReadFinding<'m> {
    /// A rule under the effect reads a place omitted by `reads` and `writes`.
    Rule {
        /// The rule's node.
        rule: NodeRef,
        /// The omitted place, bound to its model.
        place: PlaceAt<'m>,
    },
    /// An argument of a call reads a place omitted by `reads` and `writes`.
    Argument {
        /// The effect's or rule's node.
        line: NodeRef,
        /// The node of the call.
        at: NodeRef,
        /// What is called.
        callee: CalleeRef<'m>,
        /// The omitted place, bound to its model.
        place: PlaceAt<'m>,
    },
    /// A call the effect makes reads a place omitted by `reads` and `writes`.
    Call {
        /// The effect's or rule's node.
        line: NodeRef,
        /// The node of the call.
        at: NodeRef,
        /// What is called.
        callee: CalleeRef<'m>,
        /// The omitted place, bound to its model.
        place: PlaceAt<'m>,
    },
    /// A place listed in `reads` that the effect does not read before the step.
    Unused {
        /// The effect's node.
        effect: NodeRef,
        /// The node of the listed place in `reads`.
        at: NodeRef,
        /// The unused place, bound to its model.
        place: PlaceAt<'m>,
    },
}

/// What a doer's `do` list and rules write against its `writes` frame,
/// collected in one walk per rule.
#[derive(Clone, Debug)]
pub struct DoerWrites<'m> {
    /// Each call the doer's `do` list and rules make, with its unframed writes.
    pub calls: Vec<CallOutsideFrame<'m>>,
    /// Each place a rule under the doer primes outside its `writes` frame.
    pub primed: Vec<PrimeOutsideFrame<'m>>,
}

/// A place a rule under a doer primes that the doer's `writes` frame omits.
#[derive(Clone, Debug)]
pub struct PrimeOutsideFrame<'m> {
    rule: NodeRef,
    at: NodeRef,
    place: PlaceAt<'m>,
}

impl<'m> PrimeOutsideFrame<'m> {
    /// The node of the rule that primes the place.
    #[must_use]
    pub const fn rule(&self) -> NodeRef {
        self.rule
    }

    /// The node of the prime.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        self.at
    }

    /// The primed place, bound to its model.
    #[must_use]
    pub const fn place(&self) -> &PlaceAt<'m> {
        &self.place
    }
}

/// A call an effect or a definition with a frame makes, through its `do`
/// list or a rule under it, with each place it writes, carried to its
/// doer's site, that no place its doer's `writes` names holds.
#[derive(Clone, Debug)]
pub struct CallOutsideFrame<'m> {
    callee: CalleeRef<'m>,
    at: NodeRef,
    line: NodeRef,
    unframed: Vec<Place>,
}

impl<'m> CallOutsideFrame<'m> {
    /// What it calls.
    #[must_use]
    pub const fn callee(&self) -> CalleeRef<'m> {
        self.callee
    }

    /// The node of the call.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        self.at
    }

    /// The line it is made on: its doer's own for a call of the `do`
    /// list, the rule's for a call a rule makes.
    #[must_use]
    pub const fn line(&self) -> NodeRef {
        self.line
    }

    /// Each place it writes that its doer's `writes` omits, bound to its model:
    /// empty where the call reaches every place or every place it writes is
    /// framed; a call with no site yields no entry.
    pub fn unframed(&self) -> impl Iterator<Item = PlaceAt<'m>> + '_ {
        let model = self.callee.model;
        self.unframed
            .iter()
            .cloned()
            .map(move |place| PlaceAt::new(model, place))
    }
}

impl Eq for CalleeRef<'_> {}

impl<'m> CalleeRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, callee: Callee) -> CalleeRef<'m> {
        CalleeRef { model, callee }
    }

    /// The declaration it calls.
    #[must_use]
    pub fn declared(&self) -> Declared<'m, Any> {
        Declared::of(self.model, self.callee.symbol())
    }

    /// The path of the declaration it calls.
    #[must_use]
    pub fn path(&self) -> NodePath {
        self.declared().path()
    }

    /// Whether a step makes it.
    #[must_use]
    pub fn makes_step(&self) -> bool {
        self.callee.makes_step()
    }

    /// The places a call of it writes, bound to its model.
    #[must_use]
    pub fn writes(&self) -> ReachAt<'m> {
        let model: &'m Modelled = self.model;
        ReachAt::borrowed(model, model.signature(self.callee).writes())
    }

    /// The places its own `writes` line declares, bound to its model; none
    /// where this callee has no modelled footprint (such as an unmade or broken answer).
    #[must_use]
    pub fn declared_writes(&self) -> Option<ReachAt<'m>> {
        let model: &'m Modelled = self.model;
        let footprint = model.try_signature(self.callee)?;
        Some(ReachAt::borrowed(model, footprint.declared_writes()))
    }

    /// How a call of it waits: not at all where it, or an effect on its path, is `via
    /// process.detached`; for the answer of an op; or blocked by an effect `blocking` marks,
    /// at any depth, with what it reaches that waits.
    #[must_use]
    pub fn waits(&self) -> CallWait {
        let reached = self.model.reaching().of(self.callee);
        let Some(&(waited, blocks, _)) = reached.waits.first() else {
            return CallWait::NotWaited;
        };
        let symbols = self.model.signed().names().symbols();
        let through = (waited != self.callee.symbol()).then(|| symbols.path(waited));
        let waiting = Waiting::through_path(through);
        if blocks {
            CallWait::Blocks(waiting)
        } else {
            CallWait::Answer(waiting)
        }
    }

    /// Each effect `via clock.blocking` a call of it waits for, at any depth, that no
    /// `process.detached` on the path cuts off, with how many calls wait on it and the callee
    /// where that is another effect. A blocking effect is one call, so what it calls is not
    /// walked.
    #[must_use]
    pub(super) fn blocks(&self, reaching: &mut Reaching<'m>) -> Vec<Blocking<'m>> {
        let model = self.model;
        let reached = reaching.of(self.callee);
        let waits = reached.waits.iter().filter(|(_, blocks, _)| *blocks);
        let called = || self.declared().path();
        let blocking = waits.filter_map(|&(effect, _, times)| {
            let through = (effect != self.callee.symbol()).then(called);
            Some((
                Declared::of(model, effect),
                through,
                NonZeroU32::new(times)?,
            ))
        });
        blocking.collect()
    }
}

/// How a call waits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CallWait {
    /// It is not waited for.
    NotWaited,
    /// It waits for the answer of an op.
    Answer(Waiting),
    /// It blocks: an effect `via clock.blocking` is on its path.
    Blocks(Waiting),
}

impl CallWait {
    /// What this call waits on, whether an op's answer or a blocking effect.
    #[must_use]
    pub const fn waiting(&self) -> Option<&Waiting> {
        match self {
            CallWait::NotWaited => None,
            CallWait::Answer(waiting) | CallWait::Blocks(waiting) => Some(waiting),
        }
    }
}

/// An obligation the elaborator recorded in a body of the own layer, with
/// the facts in force there: a value stands where a type asks a refinement
/// of it. Equal by the obligation it is and the types it is asked at.
#[derive(Clone, Copy)]
pub struct ObligationRef<'m> {
    pub(super) model: &'m Modelled,
    /// The body it stands in.
    pub(super) of: BodyKey,
    pub(crate) owed: Owed<'m>,
    /// What each type parameter that the body reads as more than itself stands for.
    types: &'m [(TypeParamId, TyId)],
}

impl PartialEq for ObligationRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.owed == other.owed && self.types == other.types
    }
}

impl Eq for ObligationRef<'_> {}

impl std::hash::Hash for ObligationRef<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.owed.hash(state);
    }
}

impl std::fmt::Debug for ObligationRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.owed.fmt(f)
    }
}

impl<'m> ObligationRef<'m> {
    /// The obligation `owed` of the body `of` of `model` read where its type parameters are
    /// `types`, none where the check of the callee whose call gives the value shows it.
    fn asked(
        model: &'m Modelled,
        of: BodyKey,
        owed: Owed<'m>,
        types: &'m [(TypeParamId, TyId)],
    ) -> Option<ObligationRef<'m>> {
        if let Arose::Again(callee) = owed.arose
            && let Form::Call(_, given, _) = owed.value.form()
        {
            let by = callee.callable();
            if by.is_some_and(|by| model.shows_type_where_shared(by)) {
                return None;
            }
            let signed = model.signed();
            let symbols = signed.names().symbols();
            let callee = callee.generic(symbols)?;
            let (params, stand): (Vec<_>, Vec<_>) = types.iter().copied().unzip();
            let given = symbols.type_params_of(callee).into_iter().zip(given.iter());
            let given = given.filter_map(|(param, given)| {
                let given = signed.types().filled(given.ty()?, &params, &stand);
                Some((param, given))
            });
            model.unshown(callee, given)?;
        }
        // An attribute that lacks a required field in effect already reports
        // `attrs.missing` (or its misuse error) and is asked no `where` whole.
        if let BodyKey::Attribute(_) = of
            && matches!(owed.arose, Arose::Built(_))
            && let Form::Op(Operation::Make {
                of: Constructed::Record(record),
                fields,
                ..
            }) = owed.value.form()
        {
            let missing = fields.iter().any(|(field, source)| {
                let FieldSource::Inherited(on) = *source else {
                    return false;
                };
                model.bodies().view(Valued::Default(*field)).is_none()
                    && model.inherited_attr_field(on, record, *field).is_none()
            });
            if missing {
                return None;
            }
        }
        Some(ObligationRef {
            model,
            of,
            owed,
            types,
        })
    }

    /// The underlying elaborated obligation.
    #[must_use]
    pub const fn owed(&self) -> Owed<'m> {
        self.owed
    }

    /// Each type parameter that its body reads as more than itself, with the type it stands
    /// for: none where it is asked of values that are all something.
    #[must_use]
    pub const fn types(&self) -> &'m [(TypeParamId, TyId)] {
        self.types
    }

    /// The node of the value it is asked of.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        self.owed.value.at()
    }

    /// The refinement it asks.
    #[must_use]
    pub const fn asks(&self) -> RefineId {
        self.owed.ask.refine
    }

    /// The declaration that states the refinement it asks.
    #[must_use]
    pub fn stated_by(&self) -> Declared<'m, Any> {
        self.model.stated_by(self.owed.ask)
    }

    /// The place that asks the value's type of it, as a message says it,
    /// each name cited.
    #[must_use]
    pub fn asked_by(&self) -> CitedText<Cited> {
        self.owed.arose.said(self.model.signed().names())
    }

    /// Whether it asks that `the x ∈ S where P` finds one member at most.
    #[must_use]
    pub fn is_of_the_one(&self) -> bool {
        let the_one = Callee::Fn(self.model.vocab().the_one);
        matches!(self.owed.arose, Arose::Argument { callee, .. } if *callee == the_one)
    }

    /// The error its body holds, which shows itself, none where the body
    /// is sound.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        self.owed.value.body().error()
    }

    /// The declaration whose body owns this obligation.
    #[must_use]
    pub fn owner(&self) -> Declared<'m, Any> {
        Declared::of(self.model, self.owed.value.body().owner())
    }

    /// Whether it is in the text of a contract, which `via holds_by` beside that says nothing
    /// of: the rules it names show the answer stated there.
    #[must_use]
    pub fn is_in_a_contract(&self) -> bool {
        let text = self.owed.value.body();
        let of = Callable::of(text.owner()).filter(|of| self.model.is_left_open(of.symbol()));
        let contract = of.and_then(|of| self.model.bodies().view(of));
        contract.is_some_and(|contract| std::ptr::eq(contract.built(), text))
    }

    /// The callable whose body owns this obligation, if any.
    #[must_use]
    pub fn owner_callable(&self) -> Option<Declared<'m, kind::CallableDecl>> {
        let callable = self
            .model
            .bodies()
            .callable_of_terms(self.owed.value.body())?;
        Some(Declared::of(self.model, callable.symbol()))
    }
}

impl Modelled {
    /// Each obligation of each body of the own layer, and again at the types that some call
    /// reads that body at which may break there what holds of a type parameter as a type of
    /// its own.
    pub fn obligations(&self) -> impl Iterator<Item = ObligationRef<'_>> {
        self.bodies().each::<BodyKey>().flat_map(move |(of, body)| {
            let again = self.read_where_shared(of, body.built());
            let each = std::iter::once(&[][..]).chain(again);
            each.flat_map(move |types| {
                let owed = body.built().owed();
                owed.filter_map(move |owed| ObligationRef::asked(self, of, owed, types))
            })
        })
    }

    /// Whether the obligations of the body of `of` show that what it gives is of its type
    /// whatever types its calls give it. Those of a body are asked again where a call gives it a
    /// type that shares a value with one it tells apart. What is shown of any other body is so
    /// of every type.
    #[must_use]
    pub fn shows_type_where_shared(&self, of: Callable) -> bool {
        self.signed().names().symbols().is_design(of.symbol())
            && self.bodies().view(of).is_some()
            && !self.is_open(of)
    }

    /// What the type parameters that the body `terms` of `key` reads stand for where a call gives
    /// them types that share a value with those they are told apart from: one run for each such
    /// call that gives no less than another. What is stated of a function is taken of no such
    /// call.
    fn read_where_shared(&self, key: BodyKey, terms: &Terms) -> Vec<&[(TypeParamId, TyId)]> {
        let is_stated = match key {
            BodyKey::Rule(rule) => self.handle::<kind::Rule>(rule).callable().is_some(),
            _ => Callable::of(terms.owner()).is_some_and(|of| self.is_left_open(of.symbol())),
        };
        if is_stated {
            return Vec::new();
        }
        let signed = self.signed();
        let read = (signed.types(), signed.names().symbols());
        self.told().read_where_shared(terms, read)
    }

    /// Each body of the own layer as written, whatever its state.
    pub fn written_bodies(&self) -> impl Iterator<Item = &Terms> {
        self.bodies()
            .each::<BodyKey>()
            .map(|(_, viewed)| viewed.built())
    }

    /// Std's root module.
    #[must_use]
    pub fn std_root(&self) -> Declared<'_, kind::Module> {
        Declared::of(self, self.signed().names().std_root().symbol())
    }

    /// The module of std, beside the library's, that a design's files see by
    /// its bare name: std was read with it.
    #[must_use]
    pub fn bare_module(&self) -> Declared<'_, kind::Module> {
        Declared::of(self, self.signed().names().bare().symbol())
    }

    /// Std's `wire` attribute record.
    #[must_use]
    pub fn wire_mark(&self) -> Declared<'_, kind::Record> {
        Declared::of(self, self.vocab().wire.wire.symbol())
    }

    /// Every `const` referenced outside tautological rules and callables.
    #[must_use]
    pub fn used_consts_in_nontrivial_bodies(&self) -> BTreeSet<ConstId> {
        let mut tautology_spans: Vec<Span> = Vec::new();
        for rule in self.declared_by_design::<kind::Rule>() {
            if (rule.is_tautology() || rule.has_tautological_subexpr())
                && let Some(at) = rule.at()
            {
                tautology_spans.push(self.span(at));
            }
        }
        for function in self.declared_by_design::<kind::Fn>() {
            if Declared::<kind::CallableDecl>::from(function).has_tautological_subexpr()
                && let Some(at) = function.at()
            {
                tautology_spans.push(self.span(at));
            }
        }
        for answer in self.declared_by_design::<kind::Answer>() {
            if Declared::<kind::CallableDecl>::from(answer).has_tautological_subexpr()
                && let Some(at) = answer.at()
            {
                tautology_spans.push(self.span(at));
            }
        }
        for method in self.declared_by_design::<kind::Method>() {
            if Declared::<kind::CallableDecl>::from(method).has_reflexive_eq()
                && let Some(at) = method.at()
            {
                tautology_spans.push(self.span(at));
            }
        }
        let in_tautology = |span: Span| {
            tautology_spans.iter().any(|outer| {
                span.file() == outer.file()
                    && span.start() >= outer.start()
                    && span.end() <= outer.end()
            })
        };
        let mut used = BTreeSet::new();
        for konst in self.declared_by_design::<kind::Const>() {
            if konst
                .names()
                .filter(|written| !written.declares)
                .any(|written| !in_tautology(self.span(written.node)))
            {
                used.insert(konst.id());
            }
        }
        // Also collect consts resolved during pattern/body elaboration (e.g. `match` value patterns).
        for (key, viewed) in self.bodies().each::<BodyKey>() {
            let skip = match key {
                BodyKey::Rule(id) => {
                    let rule = Declared::<kind::Rule>::of(self, id.symbol());
                    rule.is_tautology() || rule.has_tautological_subexpr()
                }
                BodyKey::Fn(id) => {
                    Declared::<kind::CallableDecl>::of(self, id.symbol()).has_tautological_subexpr()
                }
                BodyKey::Definition(id) => {
                    Declared::<kind::CallableDecl>::of(self, id.symbol()).has_tautological_subexpr()
                }
                BodyKey::Method(id) => {
                    Declared::<kind::CallableDecl>::of(self, id.symbol()).has_reflexive_eq()
                }
                _ => false,
            };
            if skip {
                continue;
            }
            let own_const = match key {
                BodyKey::Value(Valued::Const(id)) => Some(id),
                _ => None,
            };
            for id in viewed.built().const_refs() {
                if Some(id) != own_const {
                    used.insert(id);
                }
            }
        }
        used
    }

    /// Std's mark of a rule or a law checked at each value up to a size, and
    /// the field that gives the size.
    #[must_use]
    pub fn upto_mark(&self) -> (Declared<'_, kind::Record>, Declared<'_, kind::Field>) {
        let vocab = self.vocab();
        (
            Declared::of(self, vocab.upto.symbol()),
            Declared::of(self, vocab.upto_size.symbol()),
        )
    }

    /// The record the library fills the observed role with, an observed value's mark.
    #[must_use]
    pub fn observed_mark(&self) -> Option<Declared<'_, kind::Record>> {
        self.vocab()
            .observed
            .map(|record| Declared::of(self, record.symbol()))
    }

    /// The `of` field of std's observed record, where the library fills it.
    #[must_use]
    pub fn observed_of(&self) -> Option<Declared<'_, kind::Field>> {
        self.vocab()
            .observed_of
            .map(|field| Declared::of(self, field.symbol()))
    }

    /// The record the library fills the outside role with, the outside's mark.
    #[must_use]
    pub fn outside_mark(&self) -> Option<Declared<'_, kind::Record>> {
        self.vocab()
            .outside
            .map(|record| Declared::of(self, record.symbol()))
    }

    /// The `version` field of std's outside record, where the library fills it.
    #[must_use]
    pub fn outside_version(&self) -> Option<Declared<'_, kind::Field>> {
        self.vocab()
            .outside_version
            .map(|field| Declared::of(self, field.symbol()))
    }

    /// Std's `observed.fact` record, where the library fills it.
    #[must_use]
    pub fn fact_mark(&self) -> Option<Declared<'_, kind::Record>> {
        self.vocab()
            .fact
            .map(|record| Declared::of(self, record.symbol()))
    }

    /// Std's `world.part_of` record and its `of` field, where the library fills them.
    #[must_use]
    pub fn component_refines_mark(
        &self,
    ) -> Option<(Declared<'_, kind::Record>, Declared<'_, kind::Field>)> {
        let (record, field) = self.vocab().component_refines()?;
        Some((
            Declared::of(self, record.symbol()),
            Declared::of(self, field.symbol()),
        ))
    }

    /// The declaration that states the refinement `ask` asks.
    #[must_use]
    pub(crate) fn stated_by(&self, ask: &Ask) -> Declared<'_, Any> {
        Declared::of(self, self.signed().shapes().refine_owner(ask.refine))
    }
}

/// Where each declaration of a design is declared and every place that
/// names it, read once from the names its files write.
#[derive(Debug)]
pub(crate) struct Declarations {
    declared: HashMap<NodeRef, Sym>,
    unnamed: HashMap<NodeRef, Sym>,
    named: HashMap<Sym, Vec<NameWritten>>,
}

impl Declarations {
    /// The named symbol declared at `node`.
    pub(super) fn declared_at(&self, node: NodeRef) -> Option<Sym> {
        self.declared.get(&node).copied()
    }

    /// Any symbol declared at `node`, including unnamed declarations (`provides` and its `op` answers).
    pub(super) fn any_declared_at(&self, node: NodeRef) -> Option<Sym> {
        self.declared
            .get(&node)
            .or_else(|| self.unnamed.get(&node))
            .copied()
    }

    pub(crate) fn of(model: &Modelled) -> Declarations {
        let symbols = model.signed().names().symbols();
        let mut declared = HashMap::new();
        let mut unnamed = HashMap::new();
        let mut named: HashMap<Sym, Vec<(Span, NameWritten)>> = HashMap::new();
        for (sym, here) in model.signed().names().names_written() {
            if here.declares
                && let Some(at) = symbols.node(sym)
            {
                declared.entry(at).or_insert(sym);
            }
            let span = model.span(here.node);
            named.entry(sym).or_default().push((span, here));
        }
        for sym in symbols.ids() {
            if let Some(at) = symbols.node(sym)
                && !declared.contains_key(&at)
            {
                unnamed.entry(at).or_insert(sym);
            }
        }
        let named = named
            .into_iter()
            .map(|(sym, mut written)| {
                written.sort_by_key(|(span, _)| (span.file(), span.start()));
                (sym, written.into_iter().map(|(_, one)| one).collect())
            })
            .collect();
        Declarations {
            declared,
            unnamed,
            named,
        }
    }
}
