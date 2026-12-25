//! The one relation between two types. [`Relation::fit`] says whether a
//! value of one type stands where another is asked, and how. Whether two
//! types share no value, and the type two types both fit, are read off
//! it and off the same walk over what types hold, so the three agree.
//!
//! The relation is a function of two [`TyForm`]s, so it is a match and
//! no trait over the forms. Each match names every form of the first
//! type, and no arm takes "any other form" of both, so a form added
//! fails to compile where a rule must be written for it.

use fair_base::{Cited, CitedText, Parts};
use fair_lang_base::{Diagnosed, Leaf, MapParts, Reported};
use fair_names::symbols::{
    EnumId, Group as _, InterfaceId, ProvisionId, RecordId, Symbols, TypeParamId,
};

use crate::Signatures;
use crate::asks::{Records, RefineId, TypeFrame};
use crate::kind::{
    Base, EnumHeld, Holes, NameTarget, NoVar, RefTy, Solved, TyForm, TyId, TyVar, TypeOf, Types,
    kinds,
};
use crate::provide::heads::ProviderHead;
use crate::provide::{Provisions, one};
use crate::taken::{Arrived, Headed};
use fair_names::language::NodeKind;

pub mod compare;
mod unfit;

use unfit::Why;

/// A provision a value of a type reads, as the type reads it.
#[derive(Clone, Debug)]
pub struct ProvidedBy<V: TyVar = NoVar> {
    /// The provision.
    pub by: ProvisionId,
    /// The interface it states.
    pub of: InterfaceId,
    /// The provider's type parameters, each with what it stands for in the type.
    pub params: Vec<TypeParamId>,
    /// What each of the parameters stands for in the type.
    pub args: Vec<TyId<V>>,
    /// The interface it states at its arguments, over the provider's type parameters.
    pub interface: TyId<V>,
}

/// The innermost two types that do not fit, and why.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Mismatch<V = NoVar> {
    /// The type had.
    pub(crate) have: TyId<V>,
    /// The type asked.
    pub(crate) want: TyId<V>,
    /// Why the one does not fit the other.
    pub(crate) why: Why,
}

/// `ty` as a message says it, each variable as `solved` says it stands.
fn said_as<V: TyVar>(
    types: &mut Types<V>,
    solved: &impl Solved<V>,
    symbols: &Symbols,
    ty: TyId<V>,
) -> CitedText<Cited> {
    todo!()
}

impl<V: TyVar> Mismatch<V> {
    /// The words of the mismatch of `have` with `want`, each type rebuilt
    /// by what `solved` says its variables stand for, and each provision
    /// named from `sigs`.
    #[must_use]
    pub(crate) fn said(
        &self,
        (have, want): (TyId<V>, TyId<V>),
        types: &mut Types<V>,
        solved: &impl Solved<V>,
        sigs: Signatures<'_>,
    ) -> CitedText<Cited> {
        todo!()
    }
}

/// Which side of a relation a type stands on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum RelSide {
    /// The type had.
    Have,
    /// The type asked.
    Want,
}

/// A variable the answer waits for, and the type that would settle it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Waits<V = NoVar> {
    /// The variable.
    pub var: V,
    /// The side it stands on.
    pub(crate) side: RelSide,
    /// The type it stands against, as the record that writes it reads it.
    against: TyId<V>,
    /// What each type parameter `against` is written over stands for,
    /// innermost record first.
    frames: Vec<TypeArgsOf<V>>,
}

/// The type parameters of one record, and the type that stands for each.
type TypeArgsOf<V> = (Box<[TypeParamId]>, Box<[TyId<V>]>);

impl<V: TyVar> Waits<V> {
    fn new(var: &V, side: RelSide, against: TypeIn<'_, V>) -> Waits<V> {
        todo!()
    }

    /// The type the variable stands against, with each type parameter of
    /// a record it was read through replaced by what stands for it. So
    /// no type parameter of another declaration reaches what solves the
    /// variable.
    pub fn against(&self, types: &mut Types<V>) -> TyId<V> {
        todo!()
    }

    /// The same wait, read from the other side.
    fn flipped(mut self) -> Waits<V> {
        todo!()
    }
}

/// What a question about two types gives.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Answer<Y, V = NoVar> {
    /// It holds, with what shows it.
    Yes(Y),
    /// It does not hold.
    No(Mismatch<V>),
    /// It cannot be told here: a variable stands in the way.
    Open(Waits<V>),
    /// One of the types is an error, which is reported already. Nothing
    /// more is reported and nothing is proved.
    Error(Reported),
}

/// Whether a value of one type stands where another is asked. "It fits"
/// and "it fits if a refinement holds of it" are two answers.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Fit<V = NoVar> {
    /// Every value of the type had is one of the type asked, read so.
    Fits(Coercion<V>),
    /// A value of the type had is one of the type asked where each
    /// refinement the coercion asks holds of it: the place that asks
    /// the type owes them.
    Owed(Coercion<V>),
    /// It does not fit.
    No(Mismatch<V>),
    /// It cannot be told here: a variable stands in the way.
    Open(Waits<V>),
    /// One of the types is an error, which is reported already.
    Error(Reported),
}

impl<V> Fit<V> {
    /// Whether every value of the type had is one of the type asked.
    pub const fn fits(&self) -> bool {
        todo!()
    }
}

/// The type two types both fit, with nothing owed by either.
pub(crate) type Join<V = NoVar> = Answer<TyId<V>, V>;

/// Whether two types share no value that says which type it is of.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Apart<V = NoVar> {
    /// They share none.
    Disjoint,
    /// They share one, or one of them may be any type.
    Meet,
    /// It cannot be told here: a variable stands in the way.
    Open(Waits<V>),
    /// One of the types is an error, which is reported already.
    Error(Reported),
}

impl<V> Apart<V> {
    /// Whether the two types share no value: no where they share one or it
    /// cannot be told.
    ///
    /// # Errors
    /// One of the types is an error.
    pub fn disjoint(&self) -> Result<bool, Reported> {
        todo!()
    }
}

impl<Y, V> Answer<Y, V> {
    /// What shows it holds, or none where it does not hold or cannot be told.
    ///
    /// # Errors
    /// One of the types is an error.
    pub fn found(self) -> Result<Option<Y>, Reported> {
        todo!()
    }

    /// Whether it holds: no where it does not hold or cannot be told.
    ///
    /// # Errors
    /// One of the types is an error.
    pub fn holds(&self) -> Result<bool, Reported> {
        todo!()
    }

    fn then<Z>(self, with: impl FnOnce(Y) -> Z) -> Answer<Z, V> {
        todo!()
    }
}

/// How a value is read, where it is.
type How<V> = Answer<Coercion<V>, V>;

/// `inner`, or nothing to do where `inner` does nothing.
fn unless_same<V>(
    inner: Coercion<V>,
    with: impl FnOnce(Box<Coercion<V>>) -> Coercion<V>,
) -> Coercion<V> {
    todo!()
}

/// What is done with a record a record takes from, and its type arguments.
type With<'w, V, R> = &'w mut dyn FnMut(TypeIn<'_, V>, &[TyId<V>]) -> R;

/// A type with what its type parameters stand for where it is read.
struct TypeIn<'e, V> {
    ty: TyId<V>,
    env: Option<&'e TypeFrame<'e, V>>,
}

impl<V> Clone for TypeIn<'_, V> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<V> Copy for TypeIn<'_, V> {}

impl<'e, V> TypeIn<'e, V> {
    const fn part(self, ty: TyId<V>) -> TypeIn<'e, V> {
        todo!()
    }
}

/// The relation over the types of one arena.
#[derive(Debug)]
pub struct Relation<'a, V: TyVar = NoVar> {
    types: &'a Types<V>,
    records: Records<'a>,
}

#[expect(
    clippy::expl_impl_clone_on_copy,
    reason = "a derive would ask the variable to be Copy, and the relation holds none"
)]
impl<V: TyVar> Clone for Relation<'_, V> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<V: TyVar> Copy for Relation<'_, V> {}

impl<'a, V: TyVar> Relation<'a, V> {
    /// The relation over `types`, read with what `records` says each
    /// record takes its fields from.
    #[must_use]
    pub(crate) const fn new(types: &'a Types<V>, records: Records<'a>) -> Relation<'a, V> {
        todo!()
    }

    /// Whether a value of `have` stands where `want` is asked, and how
    /// it is read there.
    pub fn fit(self, have: TyId<V>, want: TyId<V>) -> Fit<V> {
        todo!()
    }

    /// Whether `a` and `b` share no value that says which type it is of.
    /// `none`, an empty list and an empty set say nothing of the type
    /// inside, so two optionals, lists or sets are apart when what they
    /// hold is. Two types of which one fits the other are never apart.
    pub fn apart(self, a: TyId<V>, b: TyId<V>) -> Apart<V> {
        todo!()
    }

    /// `at`, or what its type parameter stands for where it is read.
    fn look(self, mut at: TypeIn<'_, V>) -> TypeIn<'_, V> {
        todo!()
    }

    fn no<Y>(have: TypeIn<'_, V>, want: TypeIn<'_, V>, why: Why) -> Answer<Y, V> {
        todo!()
    }

    fn fit_in(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> How<V> {
        todo!()
    }

    /// `whole`, a refined value read into an arm, or `under`, the value
    /// refined read arm by arm, where `whole` does not hold or asks a
    /// refinement and `under` asks none.
    fn unowed(whole: How<V>, under: impl FnOnce() -> How<V>) -> How<V> {
        todo!()
    }

    /// A value of a refined type, read as one of the type refined.
    fn forget(
        self,
        have: TypeIn<'_, V>,
        had: TyId<V>,
        refine: RefineId,
        want: TypeIn<'_, V>,
    ) -> How<V> {
        todo!()
    }

    /// The arm of the sum asked that the type is read as: the arm it
    /// is, before an arm it is read as with no change of the value and
    /// nothing owed, before an arm it is read as another value of or
    /// owes a refinement in. So a value keeps the arm it is. Where no
    /// arm takes it, an arm that waits or is an error is the answer
    /// before a mismatch is.
    fn some_arm(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>, arms: &[TyId<V>]) -> How<V> {
        todo!()
    }

    /// A value of the enum `had` with the type arguments `args`, of the
    /// variants `held`: within the same enum of as many variants or more,
    /// or, where none of its variants carries fields, the name of its variant.
    fn enumerated(
        self,
        have: TypeIn<'_, V>,
        want: TypeIn<'_, V>,
        (had, args, held): (EnumId, &[TyId<V>], &EnumHeld),
    ) -> How<V> {
        todo!()
    }

    /// A value where an interface, or a meet of them, is asked: one of an
    /// interface that is or includes each, or of a type that provides each,
    /// read through the one provision of the type that states each.
    fn provided(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> How<V> {
        todo!()
    }

    /// Whether a value of the interface or the meet `have` is one of the
    /// one interface `want`: it is it at the same arguments, or includes it.
    fn read_as(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> Answer<(), V> {
        todo!()
    }

    /// The one provision of the type `have` that states the interface
    /// `want` at its arguments, with the one it states of each interface
    /// `want` includes: two that would both answer are refused.
    fn provision(
        self,
        have: TypeIn<'_, V>,
        want: TypeIn<'_, V>,
    ) -> Answer<Vec<(InterfaceId, ProvisionId)>, V> {
        todo!()
    }

    /// Each provision a value of `have` reads: each its type's constructor
    /// states whose provider `have` is a value of, with what the
    /// provider's type parameters stand for there. Every reader that asks
    /// which provision a value reads starts from this one walk.
    #[must_use]
    pub fn provisions_of(self, have: TyId<V>) -> Vec<ProvidedBy<V>> {
        todo!()
    }

    fn provided_in(self, have: TypeIn<'_, V>) -> Vec<ProvidedBy<V>> {
        todo!()
    }

    /// Whether `have` is a value of `pattern`, a provider's type over its
    /// own type parameters, with what each parameter stands for put in
    /// `binds`.
    fn bind(
        self,
        pattern: TyId<V>,
        have: TypeIn<'_, V>,
        binds: &mut Vec<(TypeParamId, TyId<V>)>,
    ) -> bool {
        todo!()
    }

    /// The forms no rule above reads: each fits its own form alone.
    fn plain(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> How<V> {
        todo!()
    }

    /// Element-wise structural fit between two tuple types of matching arity.
    fn tuple(
        self,
        have: TypeIn<'_, V>,
        had: &[TyId<V>],
        want: TypeIn<'_, V>,
        asked: &TyForm<V>,
    ) -> How<V> {
        todo!()
    }

    /// The type arguments of one record or enum against the same one's.
    fn args(
        self,
        have: TypeIn<'_, V>,
        had: &[TyId<V>],
        want: TypeIn<'_, V>,
        asked: &[TyId<V>],
    ) -> How<V> {
        todo!()
    }

    fn record(
        self,
        have: TypeIn<'_, V>,
        had: RecordId,
        args: &[TyId<V>],
        want: TypeIn<'_, V>,
    ) -> How<V> {
        todo!()
    }

    /// What `with` gives for the record or the interface `to` as `of`
    /// takes from it, directly or through others: `to` with the type
    /// arguments `of`'s spreads or includes give it, where they are read.
    fn supers<H: Headed, R>(
        self,
        env: Option<&TypeFrame<'_, V>>,
        of: H,
        args: &[TyId<V>],
        to: H,
        with: With<'_, V, R>,
    ) -> Option<R> {
        todo!()
    }

    /// Whether the record `of` is `to` or takes its fields from it.
    fn takes(self, of: RecordId, to: RecordId) -> bool {
        todo!()
    }

    /// Whether `a` and `b` are one type: each fits the other with
    /// nothing owed. A variable or an error in either is the answer.
    fn one_type(self, a: TypeIn<'_, V>, b: TypeIn<'_, V>, differ: How<V>) -> How<V> {
        todo!()
    }

    /// A template fits one whose record has a field for each of its holes.
    fn holes_fit(
        self,
        have: TypeIn<'_, V>,
        want: TypeIn<'_, V>,
        (asked, had): (TyId<V>, TyId<V>),
    ) -> How<V> {
        todo!()
    }

    /// A name of declared values, each of the plain record asked, read as that record.
    fn named_record(self, had: &RefTy<V>, want: TyId<V>) -> Option<How<V>> {
        todo!()
    }

    fn reference(self, have: TypeIn<'_, V>, had: &RefTy<V>, want: TypeIn<'_, V>) -> How<V> {
        todo!()
    }

    fn apart_in(self, a: TypeIn<'_, V>, b: TypeIn<'_, V>) -> Apart<V> {
        todo!()
    }

    /// Two types of the forms that hold values of their own form alone:
    /// apart unless they are of one form and what they hold meets.
    fn apart_plain(self, a: TypeIn<'_, V>, b: TypeIn<'_, V>) -> Apart<V> {
        todo!()
    }

    /// Whether two types of the design's own nodes name no node in common.
    fn refs_apart(
        self,
        a: TypeIn<'_, V>,
        x: &RefTy<V>,
        b: TypeIn<'_, V>,
        y: &RefTy<V>,
    ) -> Apart<V> {
        todo!()
    }

    /// Apart where any two types at one place are.
    fn any_apart(
        self,
        a: TypeIn<'_, V>,
        xs: &[TyId<V>],
        b: TypeIn<'_, V>,
        ys: &[TyId<V>],
    ) -> Apart<V> {
        todo!()
    }

    /// Two records share a value where they are one record, or one takes
    /// its fields from the other, and no two type arguments are apart.
    fn records(
        self,
        a: TypeIn<'_, V>,
        (x, xs): (RecordId, &[TyId<V>]),
        b: TypeIn<'_, V>,
        (y, ys): (RecordId, &[TyId<V>]),
    ) -> Apart<V> {
        todo!()
    }

    fn enums(
        self,
        a: TypeIn<'_, V>,
        (x, xs, held): (EnumId, &[TyId<V>], &EnumHeld),
        b: TypeIn<'_, V>,
        (y, ys, among): (EnumId, &[TyId<V>], &EnumHeld),
    ) -> Apart<V> {
        todo!()
    }
}

impl Records<'_> {
    /// The type `a` and `b` both fit with nothing owed, built of what
    /// they are built of: the one the other fits, or the same form over
    /// what their parts both fit. A refinement only one of them has is
    /// left behind, so the join of `T` and `T where P` is `T`. It makes
    /// a sum only of two sums, so two types with no such type are a mismatch. The join
    /// of `a` and `b` is the join of `b` and `a`.
    pub fn join<V: TyVar>(self, types: &mut Types<V>, a: TyId<V>, b: TyId<V>) -> Join<V> {
        todo!()
    }

    /// The join of the sum `sum` of the arms `arms` and a type `other` that
    /// is no sum and fits none of it: where the two share a value, the sum
    /// with each arm that joins `other` read as that join, and `other` an
    /// arm of its own where none does.
    fn join_arms<V: TyVar>(
        self,
        types: &mut Types<V>,
        (sum, arms): (TyId<V>, &[TyId<V>]),
        other: TyId<V>,
    ) -> Join<V> {
        todo!()
    }

    /// The join of two types of which neither fits the other: the same
    /// form over what their parts both fit, where they are of one form.
    fn join_plain<V: TyVar>(self, types: &mut Types<V>, a: TyId<V>, b: TyId<V>) -> Join<V> {
        todo!()
    }

    fn join_all<V: TyVar>(
        self,
        types: &mut Types<V>,
        xs: &[TyId<V>],
        ys: &[TyId<V>],
    ) -> Answer<Vec<TyId<V>>, V> {
        todo!()
    }
}

impl<Y, V: TyVar> Answer<Y, V> {
    fn then_in<Z>(
        self,
        types: &mut Types<V>,
        with: impl FnOnce(&mut Types<V>, Y) -> Z,
    ) -> Answer<Z, V> {
        todo!()
    }
}

/// How a value of a base type is read as one of the base type it holds,
/// or why it is not: the walk of `Relation::plain`.
pub(crate) fn base_fit<V>(had: Base, asked: Base) -> Result<Coercion<V>, Why> {
    todo!()
}

/// `Coercion`'s forms.
pub mod coercion {
    use fair_lang_base::{Diagnosed, Leaf};

    use super::{Coercion, Wrap};
    use crate::kind::{NoVar, TyId};
    use fair_names::symbols::RecordId;

    /// As it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct Same;

    /// An int as the ratio it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct IntToRatio;

    /// A text written out, read as a path. No type says a text is written
    /// out, so only the stage that types a literal gives this.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct WrittenTextAsPath;

    /// `none` as an optional.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct Absent;

    /// A value of an enum whose variants carry nothing as the name of the
    /// variant it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct Variant;

    /// The value as it is, read at a type that holds it in another way,
    /// and then as the second says.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Wrapped<V = NoVar>(pub Wrap<V>, pub Box<Coercion<V>>);

    /// A value of a sum, by the arm it is of: each arm of the sum had, by
    /// its type, with how a value of it is read.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct ByArm<V = NoVar>(pub Box<[(TyId<V>, Coercion<V>)]>);

    /// A record as one it takes its fields from.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Upcast<V = NoVar> {
        /// The record it is read as.
        pub to: RecordId,
        /// How its type arguments are read as that record's.
        pub then: Box<Coercion<V>>,
    }

    /// Each element of a list or a set.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Element<V = NoVar>(pub Box<Coercion<V>>);

    /// Each key and each value of a map.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Pair<V = NoVar>(pub Box<Coercion<V>>, pub Box<Coercion<V>>);

    /// Each element of a tuple, in order.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Tuple<V = NoVar>(pub Box<[Coercion<V>]>);

    /// Each type argument of a record or an enum.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Args<V = NoVar>(pub Box<[Coercion<V>]>);

    /// The name of a record's declared value as that value.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct NameRead {
        /// The record the value is read as: its own, or one that takes from.
        pub to: RecordId,
    }
}

/// How a value of one type is read as a value of another.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum Coercion<V = NoVar> {
    /// As it is.
    Same(coercion::Same),
    /// An int as the ratio it is.
    IntToRatio(coercion::IntToRatio),
    /// A text written out, read as a path.
    WrittenTextAsPath(coercion::WrittenTextAsPath),
    /// As the wrap says, then as the coercion inside it.
    Wrap(coercion::Wrapped<V>),
    /// `none` as an optional.
    Absent(coercion::Absent),
    /// A value of a sum, by the arm it is of.
    Arms(coercion::ByArm<V>),
    /// A record as one it takes its fields from.
    Upcast(coercion::Upcast<V>),
    /// Each element of a list or a set.
    Element(coercion::Element<V>),
    /// Each key and each value of a map.
    Pair(coercion::Pair<V>),
    /// Each element of a tuple.
    Tuple(coercion::Tuple<V>),
    /// Each type argument of a record or an enum.
    Args(coercion::Args<V>),
    /// The name of a record's declared value as that value.
    Named(coercion::NameRead),
    /// A value of an enum as the name of its variant.
    Variant(coercion::Variant),
    /// A provider's value as the interface's.
    Provides(Provisions),
}

impl<V: TyVar> Coercion<V> {
    /// The words of how a value is read as another type: the one
    /// statement of a coercion's words.
    #[must_use]
    pub fn said(&self, types: &Types<V>, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
}

impl<V> Coercion<V> {
    /// As it is.
    pub(crate) const SAME: Coercion<V> = Coercion::Same(coercion::Same);
    /// An int as the ratio it is.
    pub(crate) const INT_TO_RATIO: Coercion<V> = Coercion::IntToRatio(coercion::IntToRatio);
    /// `none` as an optional.
    pub(crate) const ABSENT: Coercion<V> = Coercion::Absent(coercion::Absent);
    /// A value of an enum as the name of its variant.
    pub(crate) const VARIANT: Coercion<V> = Coercion::Variant(coercion::Variant);

    /// `then` read at a type that holds it as `wrap` says.
    pub(crate) fn wrap(wrap: Wrap<V>, then: Coercion<V>) -> Coercion<V> {
        todo!()
    }

    /// A value of a sum, read by each arm as it says.
    pub(crate) fn arms(each: Box<[(TyId<V>, Coercion<V>)]>) -> Coercion<V> {
        todo!()
    }

    /// A record as the record `to` it takes from, its arguments read as `then`.
    pub(crate) fn upcast(to: RecordId, then: Coercion<V>) -> Coercion<V> {
        todo!()
    }

    /// Each element read as `then` says.
    pub(crate) fn element(then: Box<Coercion<V>>) -> Coercion<V> {
        todo!()
    }

    /// Each key read as `key` says and each value as `value`.
    pub(crate) fn pair(key: Coercion<V>, value: Coercion<V>) -> Coercion<V> {
        todo!()
    }

    /// Each element of a tuple read as `each` says, in order.
    pub(crate) fn tuple(each: Box<[Coercion<V>]>) -> Coercion<V> {
        todo!()
    }

    /// Each type argument read as `each` says, in order.
    pub(crate) fn args(each: Box<[Coercion<V>]>) -> Coercion<V> {
        todo!()
    }

    /// Whether the value stays as it is.
    #[must_use]
    pub const fn is_same(&self) -> bool {
        todo!()
    }

    /// The provisions a provider's value is read through, none for any
    /// other reading.
    #[must_use]
    pub const fn provides(&self) -> Option<&Provisions> {
        todo!()
    }

    /// Set 105: whether reading a value so reads another value, where any
    /// part of it does. A wrap reads the same value, held another way.
    pub fn changes_value(&self) -> bool {
        todo!()
    }

    /// Whether reading a value so asks a refinement of it, or of a part of it.
    fn owes(&self) -> bool {
        todo!()
    }

    /// Each refinement that reading a value so asks of it, or of a part
    /// of it, once.
    #[must_use]
    pub fn asked(&self) -> Vec<RefineId> {
        todo!()
    }

    fn asked_into(&self, found: &mut Vec<RefineId>) {
        todo!()
    }

    /// Whether it reads a text written out as a path, which is a path of
    /// its own and not the text.
    #[must_use]
    pub fn spells_path(&self) -> bool {
        todo!()
    }
}

// Written by hand: a derive would bound each form by the coercion it
// holds, which asks the solver the impl it is answering.
impl<P, V> Parts<P> for Coercion<V>
where
    TyId<V>: Parts<P>,
    Wrap<V>: Parts<P>,
{
    fn parts(&self, each: &mut dyn FnMut(P)) {
        todo!()
    }
}

impl<V, W, M: ?Sized, E> MapParts<W, M, E> for Coercion<V>
where
    TyId<V>: MapParts<W, M, E, Out = TyId<W>>,
    Wrap<V>: MapParts<W, M, E, Out = Wrap<W>>,
{
    type Out = Coercion<W>;

    fn try_map_parts(&self, by: &mut M) -> Result<Coercion<W>, E> {
        todo!()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
enum RetypeKind {
    Widen,
    Forget(RefineId),
    Asked(RefineId),
}

/// How a value is read at a type with the same values as its own, up to
/// a refinement.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct Retype(RetypeKind);

impl Retype {
    /// At a type that holds more of the same values.
    const WIDEN: Retype = Retype(RetypeKind::Widen);

    /// At the type a refined type refines, leaving the refinement behind.
    const fn forget(refine: RefineId) -> Retype {
        todo!()
    }

    /// At a refined type, which asks the refinement of the value.
    const fn asked(refine: RefineId) -> Retype {
        todo!()
    }

    /// The refinement it asks of the value, none where it asks none.
    #[must_use]
    const fn asks(self) -> Option<RefineId> {
        todo!()
    }
}

/// How a value is read, as it is, at a type that holds it in another way.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum Wrap<V = NoVar> {
    /// As the optional that holds it.
    Lift,
    /// As the value of an optional that is not `none`.
    Present,
    /// As the arm of a sum: the arm by its type, the same name a part's
    /// step into the arm gives it.
    Inject(TyId<V>),
    /// At a type with the same values, so with the same representation.
    Retype(Retype),
}

impl<V> Wrap<V> {
    /// The refinement it asks of the value, none where it asks none.
    const fn asks(&self) -> Option<RefineId> {
        todo!()
    }

    /// Whether it reads the value at a type with the same values.
    const fn is_retype(&self) -> bool {
        todo!()
    }
}
