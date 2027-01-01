//! The 15 versioned core term forms, their patterns, facts, domains, places,
//! binders, undecided bounds and obligations.

use std::convert::Infallible;
use std::fmt::Debug;
use std::hash::Hash;
use std::marker::PhantomData;
use std::sync::Arc;

use fair_base::{Cited, CitedText, Decimal, Name, Parts};
use fair_lang_base::{Diag, Diagnosed, Diags, Id, Leaf, MapParts, Reported};
use fair_names::codes::CheckCode;
use fair_names::layer::DeclaredFiles;
use fair_names::symbols::forms::{FormLocal, StatePlace};
use fair_names::symbols::{
    ConstId, EachId, FieldId, FieldOwner, Group, Holder, OpId, ParamId, RecordId, Sym, UnitId,
    ValueId, VariantId,
};
use fair_syntax::TextOf;
use fair_types::fit::Coercion;
use fair_types::fit::compare::Comparable;
use fair_types::kind::{Infer, LaterPart, NoVar, OpenTy, TyId, TyVar};
use fair_types::num::NumKind;
use fair_value::{Common, MemberPath};

use crate::build::{LocalSlot, PatSlot, Roots, TermSlot};
use crate::called::Callee;
use crate::handles::{KeptLocal, KeptPat, KeptTerm, LocalRef, PatRef, TermRef, ViewingTerms};
use crate::ops::{Arith, Binding, Keyed, Logic, Ordered, SetMade, TemporalOp};
use crate::{Op, ReadDepth};

/// A stage's representation of the term, local, pattern and type positions in
/// a versioned form.
pub trait Version: Copy + Clone + PartialEq + Eq + Debug + Diagnosed {
    /// Type variables held in types and coercions of this version.
    type Var: TyVar + Clone + Copy + PartialEq + Eq + Hash + Debug + Diagnosed;
    /// A child term.
    type Term: Clone + Copy + PartialEq + Eq + Debug + Diagnosed;
    /// A bound local.
    type Local: Clone + Copy + PartialEq + Eq + Debug + Diagnosed;
    /// A pattern.
    type Pat: Clone + Copy + PartialEq + Eq + Debug + Diagnosed;
    /// A type.
    type Ty: Clone + Copy + PartialEq + Eq + Hash + Debug + Diagnosed;
}

/// Forms while elaboration builds a body, holding open types and draft ids.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub struct Building;

impl Version for Building {
    type Var = Infer;
    type Term = Built;
    type Local = BuiltLocal;
    type Pat = BuiltPat;
    type Ty = OpenTy;
}

/// Forms stored in a finished [`crate::Terms`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub struct Kept;

impl Version for Kept {
    type Var = NoVar;
    type Term = TermId;
    type Local = LocalId;
    type Pat = PatId;
    type Ty = TyId;
}

/// Forms read through a [`TermRef`] or [`PatRef`], holding handle references.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Viewed<'b>(pub(crate) PhantomData<&'b ()>);

impl Diagnosed for Viewed<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl<'b> Version for Viewed<'b> {
    type Var = NoVar;
    type Term = TermRef<'b>;
    type Local = LocalRef<'b>;
    type Pat = PatRef<'b>;
    type Ty = TyId;
}

macro_rules! position_newtype {
    ($(#[$doc:meta])* $vis:vis struct $name:ident($inner:ty);) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        $vis struct $name(pub(crate) Id<$inner>);

        impl Diagnosed for $name {
            fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
        }

        impl LaterPart for $name {}
    };
}

position_newtype! {
    /// A term built in a [`crate::Build`], before the body is finished.
    pub struct Built(TermSlot);
}

position_newtype! {
    /// A local declared in a [`crate::Build`], before the body is finished.
    pub struct BuiltLocal(LocalSlot);
}

position_newtype! {
    /// A pattern built in a [`crate::Build`], before the body is finished.
    pub struct BuiltPat(PatSlot);
}

position_newtype! {
    /// A kept term's position in [`crate::Terms`].
    pub struct TermId(KeptTerm);
}

position_newtype! {
    /// A kept local's position in [`crate::Terms`].
    pub struct LocalId(KeptLocal);
}

position_newtype! {
    /// A kept pattern's position in [`crate::Terms`].
    pub struct PatId(KeptPat);
}

macro_rules! self_part {
    ($self_ty:ty; $($other:ty),* $(,)?) => {
        impl Parts<$self_ty> for $self_ty {
            fn parts(&self, each: &mut dyn FnMut($self_ty)) {
                each(*self);
            }
        }
        $(
            impl Parts<$other> for $self_ty {
                fn parts(&self, _: &mut dyn FnMut($other)) {}
            }
        )*
    };
}

self_part!(Built; BuiltLocal, BuiltPat);
self_part!(BuiltLocal; Built, BuiltPat);
self_part!(BuiltPat; Built, BuiltLocal);

self_part!(TermId; LocalId, PatId, TyId);
self_part!(LocalId; TermId, PatId, TyId);
self_part!(PatId; TermId, LocalId, TyId);

/// A mapper that carries draft positions from [`Building`] to kept positions.
pub trait CarryBuild {
    /// What an uncarried position fails with.
    type Err;

    /// The kept term for `id`.
    ///
    /// # Errors
    /// `id` was not carried.
    fn term(&mut self, id: Built) -> Result<TermId, Self::Err>;

    /// The kept local for `id`.
    ///
    /// # Errors
    /// `id` was not carried.
    fn local(&mut self, id: BuiltLocal) -> Result<LocalId, Self::Err>;

    /// The kept pattern for `id`.
    ///
    /// # Errors
    /// `id` was not carried.
    fn pat(&mut self, id: BuiltPat) -> Result<PatId, Self::Err>;
}

impl<W, M, E> MapParts<W, M, E> for Built
where
    W: Version<Term = TermId>,
    M: CarryBuild + ?Sized,
    E: From<M::Err>,
{
    type Out = TermId;

    fn try_map_parts(&self, by: &mut M) -> Result<TermId, E> {
        by.term(*self).map_err(E::from)
    }
}

impl<W, M, E> MapParts<W, M, E> for BuiltLocal
where
    W: Version<Local = LocalId>,
    M: CarryBuild + ?Sized,
    E: From<M::Err>,
{
    type Out = LocalId;

    fn try_map_parts(&self, by: &mut M) -> Result<LocalId, E> {
        by.local(*self).map_err(E::from)
    }
}

impl<W, M, E> MapParts<W, M, E> for BuiltPat
where
    W: Version<Pat = PatId>,
    M: CarryBuild + ?Sized,
    E: From<M::Err>,
{
    type Out = PatId;

    fn try_map_parts(&self, by: &mut M) -> Result<PatId, E> {
        by.pat(*self).map_err(E::from)
    }
}

impl<'b> MapParts<Viewed<'b>, ViewingTerms<'b>, Infallible> for TermId {
    type Out = TermRef<'b>;

    fn try_map_parts(&self, by: &mut ViewingTerms<'b>) -> Result<TermRef<'b>, Infallible> {
        Ok(by.0.term(*self))
    }
}

impl<'b> MapParts<Viewed<'b>, ViewingTerms<'b>, Infallible> for LocalId {
    type Out = LocalRef<'b>;

    fn try_map_parts(&self, by: &mut ViewingTerms<'b>) -> Result<LocalRef<'b>, Infallible> {
        Ok(by.0.local(*self))
    }
}

impl<'b> MapParts<Viewed<'b>, ViewingTerms<'b>, Infallible> for PatId {
    type Out = PatRef<'b>;

    fn try_map_parts(&self, by: &mut ViewingTerms<'b>) -> Result<PatRef<'b>, Infallible> {
        Ok(by.0.pat(*self))
    }
}

/// A number literal as written, with the unit written after it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct NumberLit {
    /// Digits as written.
    pub value: Decimal,
    /// The unit written after it, none for a pure number.
    pub unit: Option<UnitId>,
}

/// A value written out in the source, held unscaled until read.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum Written<V: Version> {
    /// `true` or `false`.
    Truth(bool),
    /// A number as written, with its unit.
    Number(NumberLit),
    /// A plain text.
    Text(#[parts(text)] Box<str>),
    /// `none`.
    None,
    /// A text written with `{hole}` placeholders.
    Template(Arc<TextOf<Name>>),
    /// A declaration's name as a `node_ref` value.
    Name(Sym),
    /// A member of a record or an enum, as a `member[…]` value.
    Member(MemberPath),
    /// A type as a value (a subset's variants when some carry fields).
    Type(V::Ty),
    /// A check kind or code as a value.
    Check(CheckCode),
    /// `{}` where a map is asked.
    EmptyMap,
}

/// A const or a declared record value named by a term.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Atom {
    /// A `const` declaration.
    Const(ConstId),
    /// A declared `value` line of a record.
    Value(ValueId),
}

impl Atom {
    /// The symbol named.
    #[must_use]
    pub(crate) fn symbol(self) -> Sym {
        match self {
            Atom::Const(id) => id.symbol(),
            Atom::Value(id) => id.symbol(),
        }
    }
}

/// A local a form binds apart from its parameters: `self`, `result`,
/// `input` or `answer`. A body keeps it where a term of the body reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub struct FormBound<V: Version = Kept>(Option<V::Local>);

impl<V: Version> FormBound<V> {
    /// The local, where a term of the body reads it.
    #[must_use]
    pub const fn local(self) -> Option<V::Local> {
        self.0
    }
}

impl FormBound<Kept> {
    /// Views this bound local against `terms`.
    #[must_use]
    pub const fn viewed(self, terms: &crate::Terms) -> FormBound<Viewed<'_>> {
        match self.0 {
            Some(local) => FormBound(Some(terms.local(local))),
            None => FormBound(None),
        }
    }
}

impl FormBound<Building> {
    /// The local the elaborator bound by its name, where it bound one.
    #[must_use]
    pub fn of(bound: Option<&(Name, BuiltLocal)>) -> FormBound<Building> {
        FormBound(bound.map(|(_, local)| *local))
    }
}

macro_rules! empty_form_bound_parts {
    ($($part:ty),* $(,)?) => {
        $(
            impl<V: Version> Parts<$part> for FormBound<V> {
                fn parts(&self, _: &mut dyn FnMut($part)) {}
            }
        )*
    };
}

empty_form_bound_parts!(Built, BuiltLocal, BuiltPat, TermId, LocalId, PatId, TyId);

impl MapParts<Kept, Roots<'_, '_, '_>, Infallible> for FormBound<Building> {
    type Out = FormBound<Kept>;

    fn try_map_parts(&self, by: &mut Roots<'_, '_, '_>) -> Result<FormBound<Kept>, Infallible> {
        Ok(FormBound(self.0.and_then(|local| by.kept_local(local))))
    }
}

/// Where a field of a constructed value (`Operation::Make`) comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum FieldSource<V: Version> {
    /// Given by `term`.
    Given {
        /// Field expression.
        term: V::Term,
        /// Whether written as a field pun (`{ x }`).
        punned: bool,
    },
    /// Taken from `field` of the spread operand at `spread` in `Make::spreads`.
    Spread {
        /// Index of the spread operand (`0..spreads.len()`).
        spread: usize,
        /// Field read from that spread value.
        field: FieldId,
    },
    /// The field's default body.
    Default,
    /// Omitted on an attribute written on `Holder`: takes the value from the
    /// nearest inherited attribute in effect on that holder, or else its default.
    Inherited(Holder),
}

/// The line of the number table that typed an operator of arithmetic.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct ArithRule {
    /// The kind of the left operand.
    pub left: NumKind,
    /// The kind of the right operand.
    pub right: NumKind,
    /// The kind of what the operator gives.
    pub gives: NumKind,
}

/// The declaration a `Make` operation or `Arm` pattern builds or tests: a
/// variant or a record.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Constructed {
    /// A variant of an enum or op result.
    Variant(VariantId),
    /// A record.
    Record(RecordId),
}

impl Constructed {
    /// The declaration's symbol.
    #[cfg(any(test, feature = "fixture"))]
    #[must_use]
    pub(crate) fn symbol(self) -> Sym {
        match self {
            Constructed::Variant(id) => id.symbol(),
            Constructed::Record(id) => id.symbol(),
        }
    }
}

/// What `Operation::Member` tests membership in, carrying its own domain terms.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum MemberIn<V: Version> {
    /// Among the members of this collection term.
    Collection(V::Term, Comparable),
    /// Among the values of the type.
    Type(V::Ty, Comparable),
    /// Between `low` and `high`, of this number kind.
    Range(RangeOf<V>),
}

/// The core operations of [`Form::Op`], each carrying its exact typed operands.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Operation<V: Version> {
    /// `¬ a` (`lowered: false`) or the negation lowered around `≠` / `∉` (`lowered: true`).
    Not {
        /// Whether elaboration synthesized this negation around `≠` or `∉`.
        lowered: bool,
        /// Negated boolean operand.
        of: V::Term,
    },
    /// `a ∧ b`, `a ∨ b`, `a ⇒ b`, `a ⇔ b`.
    Logic(Logic, [V::Term; 2]),
    /// `a = b`. (`≠` lowers to `Not(Equal)`.)
    Equal(Common<V::Var>, Comparable, [V::Term; 2]),
    /// `<`, `≤`, `>`, `≥` in written order.
    Order(Ordered, NumKind, [V::Term; 2]),
    /// `+`, `-`, `×`, `/`.
    Arith(Arith, ArithRule, [V::Term; 2]),
    /// `-a`.
    Neg(NumKind, V::Term),
    /// `∪`, `∩`, `∖`.
    SetOp(SetMade, [V::Term; 2]),
    /// `a ⊆ b`.
    Subset([V::Term; 2]),
    /// `a ++ b`.
    Concat([V::Term; 2]),
    /// `[a, b, …]`.
    List(Box<[V::Term]>),
    /// `{a, b, …}`.
    Set(Box<[V::Term]>),
    /// `{ k: v, … }`.
    Map(Box<[(V::Term, V::Term)]>),
    /// `(a, b, …)`.
    Tuple(Box<[V::Term]>),
    /// `low .. high` as a set.
    Range([V::Term; 2]),
    /// `of.field`.
    Field(FieldId, V::Term),
    /// `of.0`: positional tuple element read.
    TupleIndex(usize, V::Term),
    /// `of.field` across arms of a sum or enum.
    ArmField(Box<[FieldId]>, V::Term),
    /// A template filled with a record of its holes: `[template, holes]`.
    Fill([V::Term; 2]),
    /// A value read as another type.
    Coerce(Coercion<V::Var>, V::Term),
    /// A variant or record built from `spreads` and `fields`.
    Make {
        /// Variant or record built.
        of: Constructed,
        /// Each value spread into it, once, in written order.
        spreads: Box<[V::Term]>,
        /// Every field of the layout, in layout order, with its source.
        fields: Box<[(FieldId, FieldSource<V>)]>,
    },
    /// `elem ∈ domain`. (`∉` lowers to `Not(Member)`.)
    Member {
        /// Value tested for membership.
        elem: V::Term,
        /// Domain kind, domain terms, and comparison witness.
        of: MemberIn<V>,
        /// Common type at which membership compares.
        at: Common<V::Var>,
    },
}

impl<P, V: Version> Parts<P> for Operation<V>
where
    Common<V::Var>: Parts<P>,
    Coercion<V::Var>: Parts<P>,
    MemberIn<V>: Parts<P>,
    V::Term: Parts<P>,
    FieldSource<V>: Parts<P>,
{
    fn parts(&self, each: &mut dyn FnMut(P)) {
        match self {
            Operation::Not { of, .. }
            | Operation::Neg(_, of)
            | Operation::Field(_, of)
            | Operation::TupleIndex(_, of)
            | Operation::ArmField(_, of) => of.parts(each),
            Operation::Logic(_, [left, right])
            | Operation::Order(_, _, [left, right])
            | Operation::Arith(_, _, [left, right])
            | Operation::SetOp(_, [left, right])
            | Operation::Subset([left, right])
            | Operation::Concat([left, right])
            | Operation::Range([left, right])
            | Operation::Fill([left, right]) => {
                left.parts(each);
                right.parts(each);
            }
            Operation::Equal(at, _, [left, right]) => {
                at.parts(each);
                left.parts(each);
                right.parts(each);
            }
            Operation::List(items) | Operation::Set(items) | Operation::Tuple(items) => {
                items.parts(each);
            }
            Operation::Map(entries) => entries.parts(each),
            Operation::Coerce(how, of) => {
                how.parts(each);
                of.parts(each);
            }
            Operation::Make {
                spreads, fields, ..
            } => {
                spreads.parts(each);
                fields.parts(each);
            }
            Operation::Member { elem, of, at } => {
                elem.parts(each);
                of.parts(each);
                at.parts(each);
            }
        }
    }
}

impl<V, W, M, E> MapParts<W, M, E> for Operation<V>
where
    V: Version,
    W: Version,
    M: ?Sized,
    Common<V::Var>: MapParts<W::Var, M, E, Out = Common<W::Var>>,
    Coercion<V::Var>: MapParts<W::Var, M, E, Out = Coercion<W::Var>>,
    MemberIn<V>: MapParts<W, M, E, Out = MemberIn<W>>,
    V::Term: MapParts<W, M, E, Out = W::Term>,
    Box<[V::Term]>: MapParts<W, M, E, Out = Box<[W::Term]>>,
    Box<[(FieldId, FieldSource<V>)]>: MapParts<W, M, E, Out = Box<[(FieldId, FieldSource<W>)]>>,
{
    type Out = Operation<W>;

    fn try_map_parts(&self, by: &mut M) -> Result<Operation<W>, E> {
        Ok(match self {
            Operation::Not { lowered, of } => Operation::Not {
                lowered: *lowered,
                of: of.try_map_parts(by)?,
            },
            Operation::Logic(op, [left, right]) => {
                Operation::Logic(*op, [left.try_map_parts(by)?, right.try_map_parts(by)?])
            }
            Operation::Equal(at, plain, [left, right]) => Operation::Equal(
                at.try_map_parts(by)?,
                plain.clone(),
                [left.try_map_parts(by)?, right.try_map_parts(by)?],
            ),
            Operation::Order(op, kind, [left, right]) => Operation::Order(
                *op,
                *kind,
                [left.try_map_parts(by)?, right.try_map_parts(by)?],
            ),
            Operation::Arith(op, rule, [left, right]) => Operation::Arith(
                *op,
                *rule,
                [left.try_map_parts(by)?, right.try_map_parts(by)?],
            ),
            Operation::Neg(kind, of) => Operation::Neg(*kind, of.try_map_parts(by)?),
            Operation::SetOp(op, [left, right]) => {
                Operation::SetOp(*op, [left.try_map_parts(by)?, right.try_map_parts(by)?])
            }
            Operation::Subset([left, right]) => {
                Operation::Subset([left.try_map_parts(by)?, right.try_map_parts(by)?])
            }
            Operation::Concat([left, right]) => {
                Operation::Concat([left.try_map_parts(by)?, right.try_map_parts(by)?])
            }
            Operation::List(items) => Operation::List(items.try_map_parts(by)?),
            Operation::Set(items) => Operation::Set(items.try_map_parts(by)?),
            Operation::Map(entries) => Operation::Map(entries.try_map_parts(by)?),
            Operation::Tuple(items) => Operation::Tuple(items.try_map_parts(by)?),
            Operation::Range([low, high]) => {
                Operation::Range([low.try_map_parts(by)?, high.try_map_parts(by)?])
            }
            Operation::Field(field, of) => Operation::Field(*field, of.try_map_parts(by)?),
            Operation::TupleIndex(idx, of) => Operation::TupleIndex(*idx, of.try_map_parts(by)?),
            Operation::ArmField(fields, of) => {
                Operation::ArmField(fields.clone(), of.try_map_parts(by)?)
            }
            Operation::Fill([template, holes]) => {
                Operation::Fill([template.try_map_parts(by)?, holes.try_map_parts(by)?])
            }
            Operation::Coerce(how, of) => {
                Operation::Coerce(how.try_map_parts(by)?, of.try_map_parts(by)?)
            }
            Operation::Make {
                of,
                spreads,
                fields,
            } => Operation::Make {
                of: *of,
                spreads: spreads.try_map_parts(by)?,
                fields: fields.try_map_parts(by)?,
            },
            Operation::Member { elem, of, at } => Operation::Member {
                elem: elem.try_map_parts(by)?,
                of: of.try_map_parts(by)?,
                at: at.try_map_parts(by)?,
            },
        })
    }
}

/// What a resolved place is read of.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum PlaceRoot<V: Version> {
    /// A local of the body.
    Local(V::Local),
    /// What a step changes.
    Held(StatePlace),
}

/// A local or a state place with the fields read of it, outermost first.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct Place<V: Version> {
    /// What the fields are read of.
    pub root: PlaceRoot<V>,
    /// The fields, outermost first.
    pub fields: Vec<FieldId>,
}

/// The numbers of one kind from `low` to `high`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct RangeOf<V: Version> {
    /// Least end.
    pub low: V::Term,
    /// Greatest end.
    pub high: V::Term,
    /// Number kind of the bounds and members.
    pub at: NumKind,
}

/// What a binder's variable ranges over, or an undecided value is chosen among.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Domain<V: Version> {
    /// The members of a list or a set.
    Collection(V::Term),
    /// The values of a type.
    Type(V::Ty),
    /// The numbers of a kind from one end to the other.
    Range(RangeOf<V>),
}

impl<V: Version> Domain<V> {
    /// The numbers of `at` from `low` to `high`.
    #[must_use]
    pub const fn range(low: V::Term, high: V::Term, at: NumKind) -> Domain<V> {
        Domain::Range(RangeOf { low, high, at })
    }
}

/// A condition over a value that has no name of its own: the local that stands
/// for the value, and what holds of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct Cond<V: Version> {
    /// The local the condition names the value by.
    pub it: V::Local,
    /// What holds of the value.
    pub holds: V::Term,
}

/// What bounds a hole (`?`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum HoleLimit<V: Version> {
    /// `? ∈ S`: it is among these.
    In(Domain<V>),
    /// `? where P`: this holds of it.
    Where(Cond<V>),
}

/// A value the design has not decided (`?`) or leaves to the code (`∈ S where P`
/// or `min/max … by …` tie-break).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Undecided<V: Version> {
    /// `?`, optionally bounded and optionally carrying an interim value last.
    Hole {
        /// Optional `∈ S` or `where P` bound.
        bound: Option<HoleLimit<V>>,
        /// Optional interim value (`until …`).
        interim: Option<V::Term>,
    },
    /// `∈ S (where P)?`: any member of `of` that `holds` holds of.
    Among {
        /// Domain chosen from.
        of: Domain<V>,
        /// Optional filter condition.
        holds: Option<Cond<V>>,
    },
    /// Any of the members first by the keys of this `Binder::ByKeys` term.
    Extreme(V::Term),
}

/// A quantifier or comprehension over a domain.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Binder<V: Version> {
    /// `∀`, `∃`, `count`, `each`, `min · E` or `max · E` with a body expression.
    Value {
        /// Which quantifier.
        quant: Binding,
        /// Bound tuple variables.
        vars: Box<[V::Local]>,
        /// Domain ranged over.
        over: Domain<V>,
        /// Optional `where` filter.
        filter: Option<V::Term>,
        /// Body expression for each tuple.
        body: V::Term,
    },
    /// `min … by k1, k2`, `max … by k1, k2` or the members `each … by k1, k2`
    /// lists, ordering members by keys.
    ByKeys {
        /// What it gives of the members in their order.
        gives: Keyed,
        /// Bound tuple variables (`[var]`).
        vars: Box<[V::Local]>,
        /// Domain ranged over.
        over: Domain<V>,
        /// Optional `where` filter.
        filter: Option<V::Term>,
        /// Ordering keys `(term, descending)`.
        keys: Box<[(V::Term, bool)]>,
    },
}

/// One case of a `match`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct Arm<V: Version> {
    /// The pattern of each value matched. Empty is `else`.
    pub pats: Box<[V::Pat]>,
    /// The guard (`when …`).
    pub when: Option<V::Term>,
    /// The case's value.
    pub value: V::Term,
    /// Warning when no value reaches the case.
    pub unreached: Option<Diag>,
    /// Note when coverage rests on a partial type-arm test at this case.
    pub undecided: Option<Diag>,
}

/// The type a call gives one type parameter of what it calls.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum TypeArg<V: Version> {
    /// This type.
    Is(V::Ty),
    /// Unread by every argument and result of the call.
    Unread,
}

impl<V: Version> TypeArg<V> {
    /// The type, none where unread.
    #[must_use]
    pub const fn ty(&self) -> Option<V::Ty> {
        match self {
            TypeArg::Is(ty) => Some(*ty),
            TypeArg::Unread => None,
        }
    }
}

/// A signed number written in a pattern.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct PatNum {
    /// Whether `-` stands before it.
    pub negative: bool,
    /// Digits as written.
    pub value: Decimal,
    /// Unit written against it.
    pub unit: Option<UnitId>,
}

/// What a pattern tests of the value matched.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Test<V: Version> {
    /// A variant or record with the pattern of each field named.
    Arm(Constructed, Box<[(FieldId, V::Pat)]>),
    /// A value named, compared by value.
    Value(V::Term),
    /// `true`, `false`, a text or `none`, written out.
    Written(Written<V>),
    /// A number, or each number from the first to the second.
    Number(PatNum, Option<PatNum>),
    /// `∈ T` or `@x ∈ T`: a value of the type (including a subset's type), optionally bound.
    InType(Option<V::Local>, V::Ty),
    /// `[a, b, ...@rest]`.
    List(Box<[V::Pat]>, Option<V::Pat>),
    /// `(p, q, ...)`.
    Tuple(Box<[V::Pat]>),
}

/// A resolved pattern.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Pat<V: Version> {
    /// `_`.
    Wild,
    /// `@x`.
    Bind(V::Local),
    /// `{a, b}`: any of these.
    Any(Box<[V::Pat]>),
    /// An invalid pattern.
    Error(Reported),
    /// A test of the value matched, allowed by `Comparable`.
    Test(Test<V>, Comparable),
}

impl<V: Version> Pat<V> {
    /// The type it tests a value for itself, and not what its parts test for.
    pub(crate) const fn tested(&self) -> Option<V::Ty> {
        match self {
            Pat::Test(Test::InType(_, ty), _) => Some(*ty),
            Pat::Wild | Pat::Bind(_) | Pat::Any(_) | Pat::Error(_) | Pat::Test(..) => None,
        }
    }
}

/// Whether a place read is before or after a step.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Moment {
    /// Before the step (`x`).
    Now,
    /// After the step (`x'`).
    Primed,
}

/// One fact that holds where an obligation's value stands.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Fact<V: Version> {
    /// `cond` holds.
    Holds(V::Term),
    /// `cond` does not hold.
    Fails(V::Term),
    /// Binder local is among `Domain`.
    Member(V::Local, Domain<V>),
    /// Place at `Moment` holds a value of `V::Ty`.
    Reads(Place<V>, Moment, V::Ty),
    /// Case patterns take subjects.
    Takes(Box<[(V::Term, V::Pat)]>),
    /// Earlier case `(cases, when)` did not take subjects.
    Passed(Box<[(V::Term, V::Pat)]>, Option<V::Term>),
}

impl<V: Version> Fact<V> {
    /// Narrowed type recorded for `(key_place, key_moment)` when this fact is
    /// `Fact::Reads` on that exact place and moment.
    #[must_use]
    pub(crate) fn read_ty(&self, key_place: &Place<V>, key_moment: Moment) -> Option<V::Ty> {
        match self {
            Fact::Reads(place, moment, ty) if *moment == key_moment && place == key_place => {
                Some(*ty)
            }
            Fact::Reads(..)
            | Fact::Holds(_)
            | Fact::Fails(_)
            | Fact::Member(..)
            | Fact::Takes(_)
            | Fact::Passed(..) => None,
        }
    }
}

/// The core term forms.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Form<V: Version> {
    /// A literal, template, declaration name, type value or empty map.
    Known(Written<V>),
    /// One of the core operations with its typed child terms.
    Op(Operation<V>),
    /// A call of a std function marked with an [`Op`] role word.
    Computed(Op, Box<[TypeArg<V>]>, Box<[V::Term]>),
    /// A bound local read.
    Local(V::Local),
    /// An unprimed state place read (`var`, `instance`, or `store`).
    Held(StatePlace),
    /// A primed state or local place read (`x'`).
    Primed(Place<V>),
    /// A `const` or declared `value` read.
    Atom(Atom),
    /// A call of a function, an effect or an op.
    Call(Callee, Box<[TypeArg<V>]>, Box<[V::Term]>),
    /// `.result` or `.answer` of a step's call.
    Gave(V::Term),
    /// A quantifier or keyed extremum binder.
    Binder(Binder<V>),
    /// `match` over one or more subjects.
    Match(Box<[V::Term]>, Box<[Arm<V>]>),
    /// Pattern test (`e is p` -> `Takes([(e, p)])`).
    Takes(Box<[(V::Term, V::Pat)]>),
    /// A term narrowed to a tighter type by an enclosing condition.
    Narrowed(V::Term),
    /// A temporal operator over a run, carrying its operand terms.
    Temporal(TemporalOp<V>),
    /// A hole (`?`) or free choice (`∈ S where P`, `min/max … by …`).
    Undecided(Undecided<V>),
    /// An error term carrying the subterms elaborated under it.
    Error(Reported, Box<[V::Term]>),
}

impl<V: Version> Form<V> {
    /// The term whose value this one is, read as another type, where it is a
    /// coercion or a narrowed read.
    #[must_use]
    pub(crate) fn same_value(&self) -> Option<V::Term> {
        match self {
            Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) => Some(*of),
            Form::Op(
                Operation::Not { .. }
                | Operation::Logic(..)
                | Operation::Equal(..)
                | Operation::Order(..)
                | Operation::Arith(..)
                | Operation::Neg(..)
                | Operation::SetOp(..)
                | Operation::Subset(..)
                | Operation::Member { .. }
                | Operation::Concat(..)
                | Operation::List(_)
                | Operation::Set(_)
                | Operation::Map(_)
                | Operation::Tuple(_)
                | Operation::Range(..)
                | Operation::Make { .. }
                | Operation::Field(..)
                | Operation::TupleIndex(..)
                | Operation::ArmField(..)
                | Operation::Fill(_),
            )
            | Form::Known(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Atom(_)
            | Form::Call(..)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => None,
        }
    }

    /// How much of a run this form itself reads, apart from its children.
    #[must_use]
    pub(crate) const fn depth(&self) -> ReadDepth {
        match self {
            Form::Primed(_) => ReadDepth::Step,
            Form::Call(callee, ..) => callee.depth(),
            Form::Temporal(_) => ReadDepth::Run,
            Form::Known(_)
            | Form::Op(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Atom(_)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Undecided(_)
            | Form::Error(..) => ReadDepth::State,
        }
    }

    /// The error this form itself is, where it is `Form::Error`.
    #[must_use]
    pub(crate) const fn error(&self) -> Option<&Reported> {
        match self {
            Form::Error(why, _) => Some(why),
            Form::Known(_)
            | Form::Op(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Atom(_)
            | Form::Call(..)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Temporal(_)
            | Form::Undecided(_) => None,
        }
    }

    /// Mutable access to the type arguments of a `Call` or `Computed` form.
    pub(crate) fn type_args_mut(&mut self) -> Option<&mut Box<[TypeArg<V>]>> {
        match self {
            Form::Call(_, types, _) | Form::Computed(_, types, _) => Some(types),
            Form::Known(_)
            | Form::Op(_)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Atom(_)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => None,
        }
    }
}

/// Symbol directly named by `term` (peeling coercions and narrowings): a
/// `const` or `value` atom, a `Call` callee, or a `Field` read.
pub(crate) fn refers_of<'k, V: Version + 'k>(
    mut term: V::Term,
    kind: impl Fn(V::Term) -> &'k Form<V>,
) -> Option<Sym> {
    while let Some(of) = kind(term).same_value() {
        term = of;
    }
    match kind(term) {
        Form::Atom(atom) => Some(atom.symbol()),
        Form::Call(callee, ..) => Some(callee.symbol()),
        Form::Op(Operation::Field(field, _)) => Some(field.symbol()),
        Form::Op(
            Operation::Not { .. }
            | Operation::Logic(..)
            | Operation::Equal(..)
            | Operation::Order(..)
            | Operation::Arith(..)
            | Operation::Neg(..)
            | Operation::SetOp(..)
            | Operation::Subset(..)
            | Operation::Member { .. }
            | Operation::Concat(..)
            | Operation::List(_)
            | Operation::Set(_)
            | Operation::Map(_)
            | Operation::Tuple(_)
            | Operation::Range(..)
            | Operation::Make { .. }
            | Operation::TupleIndex(..)
            | Operation::ArmField(..)
            | Operation::Fill(_)
            | Operation::Coerce(..),
        )
        | Form::Known(_)
        | Form::Computed(..)
        | Form::Local(_)
        | Form::Held(_)
        | Form::Primed(_)
        | Form::Gave(_)
        | Form::Binder(_)
        | Form::Match(..)
        | Form::Takes(_)
        | Form::Narrowed(_)
        | Form::Temporal(_)
        | Form::Undecided(_)
        | Form::Error(..) => None,
    }
}

/// Appends the leaf conjuncts of `term` (`a ∧ b`) in order to `out`.
pub(crate) fn conjuncts_of<'k, V: Version + 'k>(
    term: V::Term,
    kind: &impl Fn(V::Term) -> &'k Form<V>,
    out: &mut Vec<V::Term>,
) {
    if let Form::Op(Operation::Logic(Logic::And, [left, right])) = kind(term) {
        conjuncts_of(*left, kind, out);
        conjuncts_of(*right, kind, out);
    } else {
        out.push(term);
    }
}

/// The two sides of `a = b`, where `kind` is `Operation::Equal`.
pub(crate) fn equated_of<V: Version>(kind: &Form<V>) -> Option<(V::Term, V::Term)> {
    let Form::Op(Operation::Equal(_, _, [left, right])) = kind else {
        return None;
    };
    Some((*left, *right))
}

/// The place that asks a type of a value, so that the value owes what the type
/// asks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Leaf)]
pub enum Arose {
    /// The argument for `param` of a call of `callee`.
    Argument {
        /// Called function, effect, or op.
        callee: Callee,
        /// Parameter receiving the argument.
        param: ParamId,
    },
    /// The input a call of this op gives it.
    Input(OpId),
    /// What this callee is defined by.
    Result(Callee),
    /// What a call of this callee gives, which the callee's own check may not show at the
    /// types the call gives.
    Again(Callee),
    /// The value of this const.
    Const(ConstId),
    /// The default of this field.
    Default(FieldId),
    /// The value given to this field of a record or variant.
    Field(FieldId),
    /// Every value of this record or variant built.
    Built(FieldOwner),
    /// The value a place holds after a step.
    Write,
    /// A place in this declaration that is none of the others.
    Within(Sym),
}

impl Arose {
    /// The place that asks, as a message says it, each name cited.
    #[must_use]
    pub fn said(&self, names: &DeclaredFiles) -> CitedText<Cited> {
        let symbols = names.symbols();
        match self {
            Arose::Argument { callee, param } => CitedText::new()
                .text("the parameter ")
                .cite(symbols.path(*param))
                .text(" of ")
                .cite(symbols.path(callee.symbol())),
            Arose::Input(op) => CitedText::new()
                .text("the input of ")
                .cite(symbols.path(*op)),
            Arose::Result(of) | Arose::Again(of) => CitedText::new()
                .text("the result of ")
                .cite(symbols.path(of.symbol())),
            Arose::Const(of) => CitedText::new().text("the const ").cite(symbols.path(*of)),
            Arose::Default(field) => CitedText::new()
                .text("the default of ")
                .cite(symbols.path(*field)),
            Arose::Field(field) => CitedText::new()
                .text("the field ")
                .cite(symbols.path(*field)),
            Arose::Built(of) => CitedText::new()
                .text("every ")
                .cite(symbols.path(of.symbol())),
            Arose::Write => CitedText::new().text("the place the step writes"),
            Arose::Within(of) => CitedText::new().text("a place in ").cite(symbols.path(*of)),
        }
    }
}

/// What binds a local: its symbol, by what it is bound by.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum LocalBinding {
    /// A parameter of the function or effect the body is of.
    Param(ParamId),
    /// A binder's name, a pattern's `@x`, or a local of the form the body stands in.
    Declared(fair_types::read::Declared),
    /// The member a machine runs an instance for: `for j ∈ S`.
    Each(EachId),
}

impl LocalBinding {
    /// The local's symbol, which every use of its name names.
    #[must_use]
    pub fn symbol(self) -> Sym {
        match self {
            LocalBinding::Param(id) => id.symbol(),
            LocalBinding::Declared(declared) => declared.symbol(),
            LocalBinding::Each(id) => id.symbol(),
        }
    }

    /// What the local stands for beyond the body that binds it.
    #[must_use]
    pub(crate) fn root(self) -> LocalRoot {
        match self {
            LocalBinding::Declared(declared) => {
                declared.form().map_or(LocalRoot::Own, LocalRoot::of_form)
            }
            LocalBinding::Each(_) => LocalRoot::Instance,
            LocalBinding::Param(param) => LocalRoot::Param(param),
        }
    }
}

/// What a local stands for beyond the body that binds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LocalRoot {
    /// The instance a machine runs over: the form's own name for it, or the
    /// member it runs an instance for.
    Instance,
    /// A parameter, whose argument a call gives.
    Param(ParamId),
    /// `this`, the value that answers an op, which a call gives first.
    Answering,
    /// The `0`-based input parameter an op takes, which a call gives.
    Input(usize),
    /// Nothing: its value is read where it is bound.
    Own,
}

impl LocalRoot {
    const fn of_form(form: FormLocal) -> LocalRoot {
        match form {
            FormLocal::Instance => LocalRoot::Instance,
            FormLocal::This => LocalRoot::Answering,
            FormLocal::Input(index) => LocalRoot::Input(index),
            FormLocal::SelfValue | FormLocal::Result | FormLocal::Answer => LocalRoot::Own,
        }
    }

    /// Whether it stands for the instance a machine runs over.
    #[must_use]
    pub(crate) const fn is_instance(self) -> bool {
        matches!(self, LocalRoot::Instance)
    }
}
