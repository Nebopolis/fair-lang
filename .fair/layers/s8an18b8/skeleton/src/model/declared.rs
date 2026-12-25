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
    Callable, ConstId, Doer, EnumId, FieldId, FieldOwner, Group, Holder, InterfaceId, MachineId,
    ModuleId, OpId, Routine, RuleId, Sym, SymbolKind, VariantId,
};
use fair_names::with_kinds;
use fair_terms::{Callee, Owed, ReadBy, Terms};
use fair_types::asks::Ask;
use fair_types::taken::Headed as _;
use fair_types::{OpSig, within};
use fair_value::EvalValue;

use super::applied::HasAttrs as _;
use super::effects::Waiting;
use super::flow::HasFlows as _;
use super::handles::{Blocking, Graded};
use super::lines::AttrRef;
use super::place::{Place, PlaceAt, Reach, ReachAt, Root};
use super::reach::Reaching;
use super::value::ModelValue;
use super::{GivesAnew, HasMachines as _, Modelled};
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
        todo!()
    }
}

impl<K> Copy for Declared<'_, K> {}

impl<K> std::fmt::Debug for Declared<'_, K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<K> PartialEq for Declared<'_, K> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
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
        todo!()
    }
}

impl<K> Copy for Held<K> {}

impl<K> std::fmt::Debug for Held<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<'m, K> Declared<'m, K> {
    /// This declaration held past the model's borrow, none for a design's:
    /// only std's role lookup makes a `Held`.
    pub(super) fn held(self) -> Option<Held<K>> {
        todo!()
    }

    /// The declaration of std `held`, in the model this handle is of, which
    /// is over the std it was found in.
    #[must_use]
    pub fn std<J>(self, held: Held<J>) -> Declared<'m, J> {
        todo!()
    }
}

// In the order declared, and then by the model, so the order agrees with `==`.
impl<K> Ord for Declared<'_, K> {
    fn cmp(&self, other: &Self) -> Ordering {
        todo!()
    }
}

impl<K> PartialOrd for Declared<'_, K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        todo!()
    }
}

impl<'m, K> Declared<'m, K> {
    pub(crate) const fn of(model: &'m Modelled, sym: Sym) -> Declared<'m, K> {
        todo!()
    }

    /// The model this declaration belongs to.
    #[must_use]
    pub const fn owner(&self) -> &'m Modelled {
        todo!()
    }

    /// The symbol identifying this declaration.
    #[must_use]
    pub const fn sym(&self) -> Sym {
        todo!()
    }

    /// The value that names the declaration, bound to its model.
    #[must_use]
    pub const fn value(self) -> ModelValue<'m> {
        todo!()
    }

    /// The typed symbol id or group identifying this declaration.
    #[must_use]
    pub fn id(&self) -> K::Id
    where
        K: Kind,
    {
        todo!()
    }

    /// The name it is declared by.
    #[must_use]
    pub fn name(&self) -> &'m Name {
        todo!()
    }

    /// Its path as a message cites it: from the design's top folder.
    #[must_use]
    pub fn path(&self) -> NodePath {
        todo!()
    }

    /// The node of the form that declares it; none for a member or a folder.
    #[must_use]
    pub fn at(&self) -> Option<NodeRef> {
        todo!()
    }

    /// The node of the form that declares it where the design's own files
    /// write it; none for std's, a member or a folder.
    #[must_use]
    pub fn at_design(&self) -> Option<NodeRef> {
        todo!()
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
        todo!()
    }
}

impl<'m, K: Kind> Declared<'m, K> {
    /// Whether it is an export: a declaration of a form of its own that another folder may name.
    #[must_use]
    pub fn exported(&self) -> bool {
        todo!()
    }

    /// What kind of declaration it is.
    #[must_use]
    pub const fn kind(&self) -> SymbolKind {
        todo!()
    }

    /// The folder or module it is declared in, or is.
    #[must_use]
    pub fn module(&self) -> Declared<'m, kind::Module> {
        todo!()
    }

    /// The declaration it is declared in; none for a top folder.
    #[must_use]
    pub fn above(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// The member of it written `name`: a field of a record or a variant
    /// of an enum.
    #[must_use]
    pub fn member(&self, name: &Name) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// The members that a value of it holds, in the order written: the
    /// fields of a record or a variant, or the variants of an enum. No
    /// other kind has any: an alias names another type's, and a unit or an
    /// interface holds none.
    pub fn members(&self) -> impl Iterator<Item = Declared<'m, Any>> + use<'m, K> {
        todo!()
    }

    /// Every place that names it, its declaration included, in the order
    /// of the files and the bytes.
    pub fn names(&self) -> impl Iterator<Item = NameWritten> + use<'m, K> {
        todo!()
    }

    /// The name or member node that declares it, none where no name does.
    #[must_use]
    pub fn declared_name(&self) -> Option<NodeRef> {
        todo!()
    }

    /// It as a declaration of any kind.
    #[must_use]
    pub const fn any(self) -> Declared<'m, Any> {
        todo!()
    }

    /// It as a declaration of the kind `J`, where it is one.
    #[must_use]
    pub fn as_kind<J: SubKind<K>>(self) -> Option<Declared<'m, J>> {
        todo!()
    }

    /// Whether an attribute of the type `mark` is in effect on it.
    #[must_use]
    pub fn carries(&self, mark: Declared<'_, kind::Record>) -> bool {
        todo!()
    }

    /// The attributes written on it, in the order written.
    pub fn attrs(&self) -> impl Iterator<Item = AttrRef<'m>> + use<'m, K> {
        todo!()
    }
}

impl Modelled {
    /// Each declaration of the kind `K` in every layer, std's first, in the order declared.
    pub fn every<K: Kind>(&self) -> impl Iterator<Item = Declared<'_, K>> {
        todo!()
    }

    /// Each declaration of the kind `K`, std's and the design's, in the order declared.
    pub fn declared<K: Kind>(&self) -> impl Iterator<Item = Declared<'_, K>> {
        todo!()
    }

    /// Each declaration of the kind `K` the design declares, std's left out.
    pub fn declared_by_design<K: Kind>(&self) -> impl Iterator<Item = Declared<'_, K>> {
        todo!()
    }

    fn rules_under(&self) -> &RulesUnder {
        todo!()
    }

    fn of_kind<'m, K: Kind>(
        &'m self,
        syms: impl Iterator<Item = Sym> + 'm,
    ) -> impl Iterator<Item = Declared<'m, K>> {
        todo!()
    }
}

impl<'m, K: Bodied> Declared<'m, K> {
    /// Its body as written, sound or not: a field's default, a const's value.
    #[must_use]
    pub fn view(&self) -> Option<Viewed<'m, K::Parts>> {
        todo!()
    }

    /// Its body, where it reads, or why it does not.
    ///
    /// # Errors
    /// Its body failed, with the error it is shown by.
    pub fn open(&self) -> Result<Option<Opened<'m, K::Parts>>, &'m Reported> {
        todo!()
    }

    /// Its body, where it has one that reads.
    #[must_use]
    pub fn sound(&self) -> Option<Opened<'m, K::Parts>> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Answer> {
    /// The op it answers, where its line reads.
    #[must_use]
    pub fn op(&self) -> Option<Declared<'m, kind::Op>> {
        todo!()
    }

    /// Whether its body states its result.
    #[must_use]
    pub fn states(&self) -> bool {
        todo!()
    }

    /// The node of each `send` and call of an op a flow carries that it makes, where its op
    /// writes, at any depth of its `do`, its rules and what they call, and that no rule of its
    /// op names: a step that calls the op through its interface makes what the rules name
    /// alone.
    pub fn unnamed(&self) -> impl Iterator<Item = NodeRef> + use<'m> {
        todo!()
    }

    /// Each rule on the op it answers, as asked of it.
    pub fn promises(&self) -> impl Iterator<Item = Promised<'m>> + use<'m> {
        todo!()
    }
}

impl Declared<'_, kind::Interface> {
    /// Whether this interface declares or includes at least one op.
    #[must_use]
    pub fn has_ops(&self) -> bool {
        todo!()
    }
}

impl Declared<'_, kind::Record> {
    /// Whether this record layout carries `etc` (open fields).
    #[must_use]
    pub fn has_etc(&self) -> bool {
        todo!()
    }
}

impl Declared<'_, kind::Const> {
    /// Whether this `const`'s value expression contains a `?` hole.
    #[must_use]
    pub fn has_hole(&self) -> bool {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Provision> {
    /// Each op of the interface it provides, less those an included interface owns, with its answer to it.
    pub fn ops(
        &self,
    ) -> impl Iterator<Item = (Declared<'m, kind::Op>, Option<Declared<'m, kind::Answer>>)> + use<'m>
    {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Op> {
    /// Each step of any machine, of the design and of std, that takes it: a transition on it, or the serving of it by its rules.
    pub fn takers(&self) -> impl Iterator<Item = super::handles::StepRef<'m>> + use<'m> {
        todo!()
    }

    /// The places its line writes; none where its signature does not read.
    #[must_use]
    pub fn writes(&self) -> Option<ReachAt<'m>> {
        todo!()
    }

    /// Whether any machine or rule of any component serves it.
    #[must_use]
    pub fn has_server(&self) -> bool {
        todo!()
    }

    /// Whether a call of it changes a place; false where its signature does not read.
    #[must_use]
    pub fn changes(&self) -> bool {
        todo!()
    }

    /// Whether a step makes a call of it, since its line reads `this` or writes; false where
    /// its signature does not read.
    #[must_use]
    pub fn made(&self) -> bool {
        todo!()
    }

    /// Each contract on it with its promise, the way a provision's ops are found.
    pub(crate) fn promises(&self) -> impl Iterator<Item = (Route<'m>, Promise)> + use<'m> {
        todo!()
    }
}

impl Declared<'_, kind::Field> {
    /// The field's value in `value`, a record or a variant, where it has one.
    #[must_use]
    pub fn read(self, value: &EvalValue) -> Option<&EvalValue> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Effect> {
    /// Each var its `writes` names directly, with the node naming it.
    #[must_use]
    pub fn written_vars(&self) -> Vec<(Declared<'m, kind::Var>, NodeRef)> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Var> {
    /// The component it is declared in, none for a folder's.
    #[must_use]
    pub fn component(&self) -> Option<Declared<'m, kind::Component>> {
        todo!()
    }

    /// The records its type names, through a map's key and value.
    #[must_use]
    pub fn named_records(&self) -> Vec<Declared<'m, kind::Record>> {
        todo!()
    }

    /// The var as a whole place.
    #[must_use]
    pub(crate) fn place(&self) -> Place {
        todo!()
    }
}

impl Declared<'_, kind::Fn> {
    /// Whether the check computes it, a function std gives.
    #[must_use]
    pub fn is_computed(&self) -> bool {
        todo!()
    }

    /// Whether a `via law` attribute marks it.
    #[must_use]
    pub fn is_law(&self) -> bool {
        todo!()
    }

    /// Each refinement its result's type asks; none where it gives no value.
    #[must_use]
    pub fn result_asks(&self) -> Vec<Ask> {
        todo!()
    }
}

impl Declared<'_, kind::Fn> {
    /// Whether a contract each call assumes refines its result.
    #[must_use]
    pub fn result_refined(&self) -> bool {
        todo!()
    }

    /// Whether this function's body is an unconstrained free choice `∈ T` that adds no
    /// constraint beyond its unrefined return type.
    #[must_use]
    pub fn is_unconstrained_free(&self) -> bool {
        todo!()
    }

    /// Whether this function's body is a degenerate boolean wrapper (constant truth,
    /// identity/negated parameter, or unreferenced parameter).
    #[must_use]
    pub fn is_degenerate(&self) -> bool {
        todo!()
    }
    /// Whether this function is a detached boolean-flag truth table: a non-`pub`,
    /// standalone `fn` taking `>= 3` `bool` parameters and returning `bool` without
    /// taking any domain `record`, `enum`, `map`, `set`, or `list` parameter.
    #[must_use]
    pub fn is_detached_bool_table(&self) -> bool {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Method> {
    /// Each var its `writes` names directly, with the node naming it.
    #[must_use]
    pub fn written_vars(&self) -> Vec<(Declared<'m, kind::Var>, NodeRef)> {
        todo!()
    }

    /// Whether a contract each call assumes refines its result.
    #[must_use]
    pub fn result_refined(&self) -> bool {
        todo!()
    }

    /// Whether this inherent op's body is an unconstrained free choice `∈ T` that adds no
    /// constraint beyond its unrefined return type.
    #[must_use]
    pub fn is_unconstrained_free(&self) -> bool {
        todo!()
    }

    /// Whether its frame states what it reads, writes or does.
    #[must_use]
    pub fn frames(&self) -> bool {
        todo!()
    }

    /// Whether it takes a receiver and its frame writes and does nothing else: a step on its
    /// receiver alone.
    #[must_use]
    pub fn writes_only_receiver(&self) -> bool {
        todo!()
    }

    /// Whether its signature declares a stateful frame.
    #[must_use]
    pub fn is_framed(&self) -> bool {
        todo!()
    }

    /// Whether this inherent op's body is a degenerate boolean wrapper (constant truth,
    /// identity/negated parameter, or unreferenced parameter).
    #[must_use]
    pub fn is_degenerate(&self) -> bool {
        todo!()
    }
}

impl Declared<'_, kind::CallableDecl> {
    /// How a message names it: a function by its path, a definition as the one its provider provides.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// Whether this callable's body contains a reflexive equality `x = x`.
    #[must_use]
    pub fn has_reflexive_eq(&self) -> bool {
        todo!()
    }

    /// Whether this callable's body contains a tautological subexpression or constant branch condition.
    #[must_use]
    pub fn has_tautological_subexpr(&self) -> bool {
        todo!()
    }

    /// Whether this callable's body contains a pattern-matching expression where every arm
    /// folds to the exact same constant value.
    #[must_use]
    pub fn has_constant_output_match(&self) -> bool {
        todo!()
    }

    /// Whether this callable's body is an unconstrained free choice `∈ T` (for a function
    /// or an op answer).
    #[must_use]
    pub fn is_unconstrained_free(&self) -> bool {
        todo!()
    }
}

impl<'m> Declared<'m, kind::CallableDecl> {
    /// Each call its body makes, at any depth, with the node of the call,
    /// in the order written; none where its body does not read.
    #[must_use]
    pub fn written_calls(&self) -> Vec<(CalleeRef<'m>, NodeRef)> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::DoerDecl> {
    /// A step's call of it.
    #[must_use]
    pub fn callee(&self) -> CalleeRef<'m> {
        todo!()
    }

    /// Each call its `do` list and rules make and each place its rules prime,
    /// checked in one walk per rule against its declared `writes` frame. A call
    /// a rule reads and does not make is left out, and a call with no site
    /// yields no entry. Empty where its body fails or it has no line.
    #[must_use]
    pub fn frame_writes(&self) -> DoerWrites<'m> {
        todo!()
    }

    /// The design's own rules that stand under it as an effect or a
    /// definition with a frame, in the order declared.
    pub fn rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Machine> {
    /// The rules that stand on it where the checks of steps and runs ask
    /// them, in the order declared.
    pub fn rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        todo!()
    }
}

impl Declared<'_, kind::RoutineDecl> {
    /// Whether some rule of the design's own stands under it, as a
    /// function or definition or as an effect or definition with a frame.
    #[must_use]
    pub fn ruled(&self) -> bool {
        todo!()
    }

    /// Whether some non-tautological rule of the design's own stands under it.
    #[must_use]
    pub fn has_nontrivial_rule(&self) -> bool {
        todo!()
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

impl Declared<'_, kind::Effect> {
    /// Whether its body states a frame: what it reads, writes or does.
    #[must_use]
    pub fn frames(&self) -> bool {
        todo!()
    }

    /// Whether its signature gives a result; none where the signature does not read.
    #[must_use]
    pub fn gives(&self) -> Option<bool> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Rule> {
    /// How the rule is discharged, where its body is present and its `by` read cleanly.
    #[must_use]
    pub fn discharge(&self) -> Option<fair_names::language::Discharge> {
        todo!()
    }

    /// The events or ops named in the rule's `on` / `when` occasion list.
    #[must_use]
    pub fn on_events(&self) -> Vec<Declared<'m, Any>> {
        todo!()
    }

    /// Whether this rule has strength `must`.
    #[must_use]
    pub fn is_must(&self) -> bool {
        todo!()
    }

    /// Whether it stands across the design, under no function, op, definition,
    /// effect or machine.
    #[must_use]
    pub fn stands_alone(&self) -> bool {
        todo!()
    }

    /// Each function and op of the design whose value the rule reads that
    /// no body of the design gives, directly or through the bodies it
    /// calls: one with no body, or whose body leaves its value open.
    #[must_use]
    pub fn reads_open(&self) -> Vec<Declared<'m, Any>> {
        todo!()
    }

    /// Its body, where it is a law of the design that states what no body
    /// gives: it stands alone, the checker asks it, it reads no state, and
    /// it reads a function or an op with no body. Every reader of such an
    /// op is given it, as a law; none for any other rule.
    #[must_use]
    pub fn stated_law(&self) -> Option<crate::term::Contract<'m>> {
        todo!()
    }

    /// Its body, where every goal that reads what no body gives is given it:
    /// it is a stated law, or one the design takes by assumption, which may
    /// say what a function of std gives too.
    #[must_use]
    pub fn given_law(&self) -> Option<crate::term::Contract<'m>> {
        todo!()
    }

    /// Whether the design takes it by assumption.
    #[must_use]
    pub fn is_assumed(&self) -> bool {
        todo!()
    }

    /// Each function and op no body gives that it says something of, where
    /// goals are given it: std's too, for one taken by assumption.
    #[must_use]
    pub fn says_of(&self) -> BTreeSet<Sym> {
        todo!()
    }

    /// Whether this rule has strength `may` (permissive, never required or asked).
    #[must_use]
    pub fn is_may(&self) -> bool {
        todo!()
    }

    /// The events or ops of the rule's occasion that it holds on with no
    /// guard: none where its `when` carries a condition, and none it
    /// matches with a pattern of the event's fields.
    #[must_use]
    pub fn unguarded_events(&self) -> Vec<Declared<'m, Any>> {
        todo!()
    }

    /// Whether this rule's `then` clause is a trivial tautology (`true`, `x = x`, etc.).
    #[must_use]
    pub fn is_tautology(&self) -> bool {
        todo!()
    }

    /// Whether this rule's `when` or `then` clause contains a reflexive equality `x = x`.
    #[must_use]
    pub fn has_reflexive_eq(&self) -> bool {
        todo!()
    }

    /// Whether this rule's `when` or `then` clause contains a tautological subexpression
    /// or trivially constant branch condition.
    #[must_use]
    pub fn has_tautological_subexpr(&self) -> bool {
        todo!()
    }

    /// Whether this rule is a `must` rule whose `when` and `then` clauses reduce to ground
    /// literal calls with zero domain-collection, record, state, machine, const, or meaningfully
    /// used variable expressions.
    #[must_use]
    pub fn is_literal_only(&self) -> bool {
        todo!()
    }

    /// Its route, where it is one of the model's own.
    #[must_use]
    pub fn route(&self) -> Option<Route<'m>> {
        todo!()
    }

    /// The function or definition it stands under.
    #[must_use]
    pub(crate) fn callable(&self) -> Option<Declared<'m, kind::CallableDecl>> {
        todo!()
    }

    /// The effect or definition with a frame it stands under.
    #[must_use]
    pub(crate) fn doer(&self) -> Option<Declared<'m, kind::DoerDecl>> {
        todo!()
    }

    /// The machine it stands on where the checks of steps and runs ask it.
    #[must_use]
    pub fn machine(&self) -> Option<Declared<'m, kind::Machine>> {
        todo!()
    }

    /// The head of its `then` that ranges over a std record's declared
    /// values, where the model check decides it for each. None for any
    /// other rule or an unsound one.
    #[must_use]
    pub fn ranged(&self) -> Option<DeclaredRange<'m>> {
        todo!()
    }

    /// It under the function or definition whose every input the function
    /// check asks it of.
    #[must_use]
    pub fn for_inputs(&self) -> Option<Under<'m>> {
        todo!()
    }
}

impl<'m> Graded<'m> for Declared<'m, kind::Rule> {
    fn rule(&self) -> Declared<'m, kind::Rule> {
        todo!()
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
        todo!()
    }
}

impl<'m> Under<'m> {
    /// The function or definition it stands under.
    #[must_use]
    pub fn function(&self) -> Declared<'m, kind::CallableDecl> {
        todo!()
    }

    /// Whether each call of what it stands under assumes it as a contract,
    /// which the checker asks where the call is made, since what it stands
    /// under has no body.
    #[must_use]
    pub fn is_contract(&self) -> bool {
        todo!()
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
        todo!()
    }
}

impl<'m> Promised<'m> {
    /// The definition it is asked of.
    #[must_use]
    pub fn definition(&self) -> Declared<'m, kind::CallableDecl> {
        todo!()
    }

    /// The definition it is asked of, as an answer handle.
    #[must_use]
    pub const fn answer(&self) -> Declared<'m, kind::Answer> {
        todo!()
    }

    /// The op the definition defines, where the op writes: the rule is
    /// then asked across a call of the definition, as a step of its own.
    #[must_use]
    pub fn stepped(&self) -> Option<OpId> {
        todo!()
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
        todo!()
    }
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
        todo!()
    }

    /// The node of the prime.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        todo!()
    }

    /// The primed place, bound to its model.
    #[must_use]
    pub const fn place(&self) -> &PlaceAt<'m> {
        todo!()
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
        todo!()
    }

    /// The node of the call.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        todo!()
    }

    /// The line it is made on: its doer's own for a call of the `do`
    /// list, the rule's for a call a rule makes.
    #[must_use]
    pub const fn line(&self) -> NodeRef {
        todo!()
    }

    /// Each place it writes that its doer's `writes` omits, bound to its model:
    /// empty where the call reaches every place or every place it writes is
    /// framed; a call with no site yields no entry.
    pub fn unframed(&self) -> impl Iterator<Item = PlaceAt<'m>> + '_ {
        todo!()
    }
}

impl<'m> Declared<'m, Any> {
    /// How it, an export of this design, changed against `was` of the
    /// design it is compared with, each declaration of that design read as
    /// the one of this design `paired` says, and one of std as itself: whether
    /// it takes each value it took, and what it gives that it did not. None
    /// where it is no function, effect or op, or a signature does not
    /// compute.
    #[must_use]
    pub fn changed_from<'b>(
        &self,
        was: Declared<'b, Any>,
        paired: &dyn Fn(Declared<'b, Any>) -> Option<Declared<'m, Any>>,
    ) -> Option<super::ExportChange> {
        todo!()
    }
}

impl Eq for CalleeRef<'_> {}

impl<'m> CalleeRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, callee: Callee) -> CalleeRef<'m> {
        todo!()
    }

    /// The declaration it calls.
    #[must_use]
    pub fn declared(&self) -> Declared<'m, Any> {
        todo!()
    }

    /// The path of the declaration it calls.
    #[must_use]
    pub fn path(&self) -> NodePath {
        todo!()
    }

    /// Whether a step makes it.
    #[must_use]
    pub fn makes_step(&self) -> bool {
        todo!()
    }

    /// The places a call of it writes, bound to its model.
    #[must_use]
    pub fn writes(&self) -> ReachAt<'m> {
        todo!()
    }

    /// The places its own `writes` line declares, bound to its model; none
    /// where this callee has no modelled footprint (such as an unmade or broken answer).
    #[must_use]
    pub fn declared_writes(&self) -> Option<ReachAt<'m>> {
        todo!()
    }

    /// How a call of it waits: not at all where it, or an effect on its path, is `via
    /// process.detached`; for the answer of an op; or blocked by an effect `blocking` marks,
    /// at any depth, with what it reaches that waits.
    #[must_use]
    pub fn waits(&self) -> CallWait {
        todo!()
    }

    /// Each effect `via clock.blocking` a call of it waits for, at any depth, that no
    /// `process.detached` on the path cuts off, with how many calls wait on it and the callee
    /// where that is another effect. A blocking effect is one call, so what it calls is not
    /// walked.
    #[must_use]
    pub(super) fn blocks(&self, reaching: &mut Reaching<'m>) -> Vec<Blocking<'m>> {
        todo!()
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
        todo!()
    }
}

/// An obligation the elaborator recorded in a body of the own layer, with
/// the facts in force there: a value stands where a type asks a refinement
/// of it. Equal by the obligation it is.
#[derive(Clone, Copy)]
pub struct ObligationRef<'m> {
    model: &'m Modelled,
    pub(crate) owed: Owed<'m>,
}

impl PartialEq for ObligationRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for ObligationRef<'_> {}

impl std::hash::Hash for ObligationRef<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        todo!()
    }
}

impl std::fmt::Debug for ObligationRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<'m> ObligationRef<'m> {
    /// The underlying elaborated obligation.
    #[must_use]
    pub const fn owed(&self) -> Owed<'m> {
        todo!()
    }

    /// The node of the value it is asked of.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// The declaration that states the refinement it asks.
    #[must_use]
    pub fn stated_by(&self) -> Declared<'m, Any> {
        todo!()
    }

    /// The place that asks the value's type of it, as a message says it,
    /// each name cited.
    #[must_use]
    pub fn asked_by(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The error its body holds, which shows itself, none where the body
    /// is sound.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// The declaration whose body owns this obligation.
    #[must_use]
    pub fn owner(&self) -> Declared<'m, Any> {
        todo!()
    }

    /// The callable whose body owns this obligation, if any.
    #[must_use]
    pub fn owner_callable(&self) -> Option<Declared<'m, kind::CallableDecl>> {
        todo!()
    }
}

impl Modelled {
    /// Each obligation of each body of the own layer.
    pub fn obligations(&self) -> impl Iterator<Item = ObligationRef<'_>> {
        todo!()
    }

    /// Each obligation in the sound body of `of`, or `None` when `of` has no sound body.
    #[must_use]
    pub fn body_obligations<K: crate::term::Opens>(&self, of: K) -> Option<Vec<ObligationRef<'_>>> {
        todo!()
    }

    /// Each body of the own layer as written, whatever its state.
    pub fn written_bodies(&self) -> impl Iterator<Item = &Terms> {
        todo!()
    }

    /// Std's root module.
    #[must_use]
    pub fn std_root(&self) -> Declared<'_, kind::Module> {
        todo!()
    }

    /// The module of std, beside the library's, that a design's files see by
    /// its bare name: std was read with it.
    #[must_use]
    pub fn bare_module(&self) -> Declared<'_, kind::Module> {
        todo!()
    }

    /// Std's `wire` attribute record.
    #[must_use]
    pub fn wire_mark(&self) -> Declared<'_, kind::Record> {
        todo!()
    }

    /// Every `const` referenced outside tautological rules and callables.
    #[must_use]
    pub fn used_consts_in_nontrivial_bodies(&self) -> BTreeSet<ConstId> {
        todo!()
    }

    /// Std's mark of a rule or a law checked at each value up to a size, and
    /// the field that gives the size.
    #[must_use]
    pub fn upto_mark(&self) -> (Declared<'_, kind::Record>, Declared<'_, kind::Field>) {
        todo!()
    }

    /// The record the library fills the observed role with, an observed value's mark.
    #[must_use]
    pub fn observed_mark(&self) -> Option<Declared<'_, kind::Record>> {
        todo!()
    }

    /// The `of` field of std's observed record, where the library fills it.
    #[must_use]
    pub fn observed_of(&self) -> Option<Declared<'_, kind::Field>> {
        todo!()
    }

    /// The record the library fills the outside role with, the outside's mark.
    #[must_use]
    pub fn outside_mark(&self) -> Option<Declared<'_, kind::Record>> {
        todo!()
    }

    /// The `version` field of std's outside record, where the library fills it.
    #[must_use]
    pub fn outside_version(&self) -> Option<Declared<'_, kind::Field>> {
        todo!()
    }

    /// Std's `observed.fact` record, where the library fills it.
    #[must_use]
    pub fn fact_mark(&self) -> Option<Declared<'_, kind::Record>> {
        todo!()
    }

    /// Std's `world.part_of` record and its `of` field, where the library fills them.
    #[must_use]
    pub fn component_refines_mark(
        &self,
    ) -> Option<(Declared<'_, kind::Record>, Declared<'_, kind::Field>)> {
        todo!()
    }

    /// The declaration that states the refinement `ask` asks.
    #[must_use]
    pub(crate) fn stated_by(&self, ask: &Ask) -> Declared<'_, Any> {
        todo!()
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
        todo!()
    }

    /// Any symbol declared at `node`, including unnamed declarations (`provides` and its `op` answers).
    pub(super) fn any_declared_at(&self, node: NodeRef) -> Option<Sym> {
        todo!()
    }

    pub(crate) fn of(model: &Modelled) -> Declarations {
        todo!()
    }
}
