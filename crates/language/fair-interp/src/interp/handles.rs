//! The handles the interpreter hands a domain: each is made by fair-interp alone, with its
//! parts private, and answers only what a domain needs of it.

use std::num::NonZeroU32;

use fair_base::{Cited, CitedText};
use fair_lang_base::{Rational, Reported};
use fair_syntax::NodeRef;

use crate::eval::Eval;
use crate::moment::Moment;
use fair_names::symbols::{
    AliasId, Callable, EnumId, FieldId, FieldOwner, FnId, Group as _, OpId, ProvisionId, RecordId,
    RuleId, Sym, TypeParamId, VariantId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::MachineRef;
use fair_sema::model::place::ReachesAll;
use fair_sema::model::start::{Start, StartRule};
use fair_sema::model::told::Shared;
use fair_terms::{Callee, ReadBy};
use fair_types::SignedFiles;
use fair_types::asks::RefineId;
use fair_types::kind::TyId;
use fair_types::provide::Provisions;
use fair_value::{CheckerFault, Culprit, EvalValue, Interim, NoValue, Opaque, OpaqueKind, Value};

use super::atom::{Atom, AtomOf};
use super::interpreted::Interpreted;
use super::laws::{Defined, Moments, said_at};
pub use super::outcome::AskedOf;
pub use super::precondition::CallCheck;

/// What an arm of a data or finite sort is of the design.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ArmOf {
    /// An optional that holds no value.
    Absent,
    /// An optional that holds a value.
    Held,
    /// A sum's value at its nth arm, of this type where the sum is read
    /// at its arms' types.
    Arm(usize, Option<TyId>),
    /// A record.
    Record(RecordId),
    /// A tuple of this many elements.
    Tuple(usize),
    /// A variant of an enum, or an op's own variant.
    Variant(VariantId),
}

impl ArmOf {
    /// The arm indices in the order they are tried when placing a value:
    /// sum arms follow [`SignedFiles::arm_order`], and other data shapes keep
    /// their declared order.
    pub(super) fn order(
        arms: impl ExactSizeIterator<Item = ArmOf>,
        signed: &SignedFiles,
    ) -> Vec<usize> {
        let len = arms.len();
        let sum_tys: Option<Vec<TyId>> = arms
            .map(|arm| match arm {
                ArmOf::Arm(_, ty) => ty,
                _ => None,
            })
            .collect();
        match sum_tys {
            Some(ref tys) if !tys.is_empty() => signed.arm_order(tys),
            _ => (0..len).collect(),
        }
    }

    /// Whether the known `value` is of this arm.
    ///
    /// # Errors
    /// The arm's type cannot be read for `value` (for example an unbound type
    /// parameter, a broken layout, or an untyped sum arm).
    pub(super) fn holds(self, value: &EvalValue, model: &Modelled) -> Result<bool, NoValue> {
        match self {
            ArmOf::Absent => Ok(matches!(value, EvalValue::None)),
            ArmOf::Held => Ok(!matches!(value, EvalValue::None)),
            ArmOf::Arm(_, Some(ty)) => value.is_of(model.signed(), ty),
            ArmOf::Arm(_, None) => Err(NoValue::Fault(CheckerFault::MalformedTerm)),
            ArmOf::Record(of) => Ok(value.is_laid_for(FieldOwner::Record(of))),
            ArmOf::Tuple(arity) => {
                Ok(matches!(value, EvalValue::Tuple(elems) if elems.len() == arity))
            }
            ArmOf::Variant(of) => Ok(value.is_laid_for(FieldOwner::Variant(of))),
        }
    }
}

/// One arm of a data sort or a finite sort: a variant, a sum's member, an
/// optional's absent or present, a record's one arm. Its index is its
/// place in its sort, not an identity.
#[derive(Clone, Copy, Debug)]
pub struct ArmAt<'m> {
    index: u32,
    of: ArmOf,
    model: &'m Modelled,
}

impl<'m> ArmAt<'m> {
    /// The arm `of` at `index` of its sort.
    pub(super) const fn new(index: u32, of: ArmOf, model: &'m Modelled) -> ArmAt<'m> {
        ArmAt { index, of, model }
    }

    /// Its place among its sort's arms, from 0.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Its name in a value written as data: its declaration's path, or the
    /// word of an arm the language gives.
    #[must_use]
    pub fn written(self) -> String {
        let symbols = self.model.signed().names().symbols();
        match self.of {
            ArmOf::Absent => "none".to_owned(),
            ArmOf::Held => "some".to_owned(),
            ArmOf::Arm(nth, _) => format!("arm {nth}"),
            ArmOf::Record(of) => symbols.show(of),
            ArmOf::Tuple(_) => "tuple".to_owned(),
            ArmOf::Variant(of) => symbols.show(of),
        }
    }

    /// Whether it is an optional's present arm.
    pub(crate) const fn is_held(self) -> bool {
        matches!(self.of, ArmOf::Held)
    }

    /// Whether it is an optional's absent arm.
    pub(crate) const fn is_absent(self) -> bool {
        matches!(self.of, ArmOf::Absent)
    }

    /// Whether it is a tuple arm.
    pub(crate) const fn is_tuple(self) -> bool {
        matches!(self.of, ArmOf::Tuple(_))
    }

    /// Whether `value` is of this arm, for reading a model back.
    ///
    /// # Errors
    /// The arm's type cannot be read for `value`.
    pub(crate) fn holds(self, value: &EvalValue) -> Result<bool, NoValue> {
        self.of.holds(value, self.model)
    }

    /// The value of this arm made of `parts`, for reading a model back;
    /// none where `parts` are not its parts.
    #[must_use]
    pub fn make(self, parts: Vec<EvalValue>) -> Option<EvalValue> {
        let parts = parts.into_iter().map(Interim::from).collect();
        self.make_known(parts)?.into_whole().ok()?.leave().ok()
    }

    /// The known value of this arm made of the known `parts`, each of
    /// which may hold a template with a hole: none where `parts` are not
    /// its parts.
    pub(super) fn make_known(self, parts: Vec<Interim>) -> Option<Interim> {
        let model = self.model;
        match self.of {
            ArmOf::Absent => parts.is_empty().then_some(Interim::Whole(Value::None)),
            ArmOf::Held | ArmOf::Arm(..) => match <[Interim; 1]>::try_from(parts) {
                Ok([part]) => Some(part),
                Err(_) => None,
            },
            ArmOf::Record(of) => {
                let layouts = model.signed().names().layouts();
                let fields: Vec<_> = layouts.fields_of(of)?.ok()?.collect();
                if fields.len() != parts.len() {
                    return None;
                }
                let given = fields.into_iter().zip(parts.into_iter().map(Ok));
                Interim::record(of, layouts, given).ok()
            }
            ArmOf::Tuple(arity) => {
                if parts.len() != arity {
                    return None;
                }
                let wholes: Option<Vec<Value>> = parts
                    .into_iter()
                    .map(|part| part.into_whole().ok())
                    .collect();
                Some(Interim::Whole(Value::Tuple(wholes?.into_boxed_slice())))
            }
            ArmOf::Variant(of) => {
                let layouts = model.signed().names().layouts();
                let order: Vec<_> = layouts.payload_fields(of)?.ok()?.collect();
                if order.len() != parts.len() {
                    return None;
                }
                let wholes: Option<Vec<Value>> = parts
                    .into_iter()
                    .map(|part| part.into_whole().ok())
                    .collect();
                let given = order.into_iter().zip(wholes?);
                Value::variant(of, layouts, given).ok().map(Interim::Whole)
            }
        }
    }
}

/// What a part of an arm reads of the arm's value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PartOf {
    /// A record's or a variant's field.
    Field(FieldId),
    /// The `idx`-th element of a tuple.
    TupleSlot(usize),
    /// The value an optional holds, or the value a sum's arm is.
    Whole,
}

impl PartOf {
    /// The part of the known `value`, a value of its arm.
    pub(super) fn read(self, value: &EvalValue) -> Option<&EvalValue> {
        match self {
            PartOf::Field(field) => value.field(field),
            PartOf::TupleSlot(idx) => value.tuple_index(idx),
            PartOf::Whole => Some(value),
        }
    }
}

/// One part of an arm: a field, a payload's field, a present optional's
/// value. Its index is its place in its arm.
#[derive(Clone, Copy, Debug)]
pub struct PartAt<'m> {
    index: usize,
    of: PartOf,
    arm: ArmAt<'m>,
}

impl<'m> PartAt<'m> {
    /// The part `of` at `index` of the arm `arm`.
    pub(super) const fn new(index: usize, of: PartOf, arm: ArmAt<'m>) -> PartAt<'m> {
        PartAt { index, of, arm }
    }

    /// The arm it is a part of.
    #[must_use]
    pub const fn arm(self) -> ArmAt<'m> {
        self.arm
    }

    /// Its place among its arm's parts, from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index
    }

    /// Its name in a value written as data: its field's, or its place.
    #[must_use]
    pub fn written(self) -> String {
        match self.of {
            PartOf::Field(field) => {
                let symbols = self.arm.model.signed().names().symbols();
                symbols.get(field).name().as_str().to_owned()
            }
            PartOf::TupleSlot(nth) => nth.to_string(),
            PartOf::Whole => "value".to_owned(),
        }
    }

    /// The part of `value`, a value of its arm, for reading a model back.
    #[must_use]
    pub(crate) fn read(self, value: &EvalValue) -> Option<&EvalValue> {
        self.of.read(value)
    }

    /// The field it is, none where it is the whole of an optional or a sum's arm.
    #[must_use]
    pub(crate) const fn field(self) -> Option<FieldId> {
        match self.of {
            PartOf::Field(field) => Some(field),
            PartOf::TupleSlot(_) | PartOf::Whole => None,
        }
    }
}

/// The values of a fieldless enum, each an arm.
#[derive(Clone, Copy, Debug)]
pub struct Enumerated<'m> {
    count: NonZeroU32,
    of: EnumId,
    model: &'m Modelled,
}

impl<'m> Enumerated<'m> {
    /// The variants of `of`, of which there are `count`.
    pub(super) const fn new(count: NonZeroU32, of: EnumId, model: &'m Modelled) -> Enumerated<'m> {
        Enumerated { count, of, model }
    }

    /// The path of its enum, which names it where it is written as data.
    #[must_use]
    pub fn written(self) -> String {
        self.model.signed().names().symbols().show(self.of)
    }

    /// How many values it has.
    #[must_use]
    pub const fn count(self) -> NonZeroU32 {
        self.count
    }

    /// Its values, in order.
    pub fn arms(self) -> impl Iterator<Item = ArmAt<'m>> {
        let model = self.model;
        let each = model
            .signed()
            .names()
            .symbols()
            .variants(self.of)
            .iter()
            .copied();
        (0..).zip(each).map(move |(index, variant)| ArmAt {
            index,
            of: ArmOf::Variant(variant),
            model,
        })
    }

    /// The value `value` is, where it is one of them.
    ///
    /// # Errors
    /// An arm's type cannot be read for `value`.
    pub fn arm_of(self, value: &EvalValue) -> Result<Option<ArmAt<'m>>, NoValue> {
        for arm in self.arms() {
            if arm.holds(value)? {
                return Ok(Some(arm));
            }
        }
        Ok(None)
    }
}

/// A declaration of data as its family is made, before any part's sort is
/// folded: its arms, and how many parts each has.
#[derive(Clone, Debug)]
pub struct DeclaredData<'m> {
    arms: Vec<(ArmAt<'m>, usize)>,
}

impl<'m> DeclaredData<'m> {
    /// The declaration of the arms `arms`, each with its count of parts.
    pub(super) const fn new(arms: Vec<(ArmAt<'m>, usize)>) -> DeclaredData<'m> {
        DeclaredData { arms }
    }

    /// The record or enum symbol this data declaration is of, where it is one.
    pub(crate) fn declared_sym(&self) -> Option<Sym> {
        let (first, _) = self.arms.first()?;
        let symbols = first.model.signed().names().symbols();
        match first.of {
            ArmOf::Record(of) => Some(of.symbol()),
            ArmOf::Variant(of) => symbols.enum_of(of).map(fair_names::symbols::Group::symbol),
            ArmOf::Absent | ArmOf::Held | ArmOf::Arm(..) | ArmOf::Tuple(_) => None,
        }
    }

    /// Its name where it is written as data: its declaration's path, or the
    /// word of a structure the language gives, with how many types it is of.
    #[must_use]
    pub fn written(&self) -> String {
        let Some((first, _)) = self.arms.first() else {
            return "nothing".to_owned();
        };
        let symbols = first.model.signed().names().symbols();
        match first.of {
            ArmOf::Absent | ArmOf::Held => "optional".to_owned(),
            ArmOf::Arm(..) => format!("sum of {}", self.arms.len()),
            ArmOf::Tuple(arity) => format!("tuple of {arity}"),
            ArmOf::Record(of) => symbols.show(of),
            ArmOf::Variant(of) => {
                let declared = symbols.enum_of(of);
                declared.map_or_else(|| symbols.show(of), |of| symbols.show(of))
            }
        }
    }

    /// Whether it is the optionals.
    #[must_use]
    pub fn is_optional(&self) -> bool {
        (self.arms.iter()).any(|(arm, _)| matches!(arm.of, ArmOf::Absent))
    }

    /// Whether each value of a type it is of is one of its own: it is the optionals or a sum.
    #[must_use]
    pub fn is_union(&self) -> bool {
        (self.arms.iter()).any(|(arm, _)| matches!(arm.of, ArmOf::Held | ArmOf::Arm(..)))
    }

    /// Each arm, with how many parts it has.
    pub fn arms(&self) -> impl Iterator<Item = (ArmAt<'m>, usize)> {
        self.arms.iter().copied()
    }
}

/// The parts of a data family or of one data sort: each arm with the sort
/// of each of its parts, every one folded.
#[derive(Debug)]
pub struct DataShape<'m, S> {
    arms: Vec<ShapeArm<'m, S>>,
}

/// An arm, with the sort of each of its parts.
type ShapeArm<'m, S> = (ArmAt<'m>, Vec<(PartAt<'m>, S)>);

/// The matched arm of a value, with each part's concrete value and sort.
type MatchedArm<'m, 'v, 's, S> = (ArmAt<'m>, Vec<(&'v EvalValue, &'s S)>);

impl<'m, S> DataShape<'m, S> {
    /// The shape of the arms `arms`.
    pub(super) const fn new(arms: Vec<ShapeArm<'m, S>>) -> DataShape<'m, S> {
        DataShape { arms }
    }

    /// Each arm, with the sort of each of its parts in order.
    pub fn arms(&self) -> impl Iterator<Item = (ArmAt<'m>, &[(PartAt<'m>, S)])> {
        self.arms
            .iter()
            .map(|(arm, parts)| (*arm, parts.as_slice()))
    }

    /// The arm `value` is at, with each part's value and sort.
    ///
    /// # Errors
    /// An arm's type cannot be read for `value`.
    pub fn arm_of<'v, 's>(
        &'s self,
        value: &'v EvalValue,
    ) -> Result<Option<MatchedArm<'m, 'v, 's, S>>, NoValue> {
        let Some((first, _)) = self.arms.first() else {
            return Ok(None);
        };
        let order = ArmOf::order(
            self.arms.iter().map(|(arm, _)| arm.of),
            first.model.signed(),
        );
        for nth in order {
            let (arm, parts) = &self.arms[nth];
            if !arm.holds(value)? {
                continue;
            }
            let each = parts
                .iter()
                .map(|(part, sort)| Some((part.read(value)?, sort)));
            if let Some(parts) = each.collect::<Option<Vec<_>>>() {
                return Ok(Some((*arm, parts)));
            }
        }
        Ok(None)
    }
}

/// What a sort of values known only by identity is of the design.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum OpaqueOf {
    /// A type parameter no frame binds: every one is of the one sort.
    Param(fair_types::kind::kinds::Param),
    /// The design's own nodes and members as values (`NAME`, `KIND`, `member`).
    Ref,
    /// Types as values (`TYPE`).
    Type,
    /// Check kinds and codes as values (`check`, `check_kind`).
    Check,
    /// The values of every interface, whatever provides them.
    Interface,
    /// `none` alone.
    None,
    /// An opaque type's values.
    Alias(AliasId),
    /// An enum of no variant.
    Empty(EnumId),
    /// The nth parameter of a data family, at which the family is declared.
    DataParam(super::sorts::FamilyOf, usize),
    /// The nth type parameter of a law, which it holds at every sort of.
    LawParam(Defined, usize, TypeParamId),
}

impl OpaqueOf {
    /// Whether `other` is the same sort: every type parameter no frame binds is.
    pub(super) fn same_sort(&self, other: &OpaqueOf) -> bool {
        match (self, other) {
            (OpaqueOf::Param(_), OpaqueOf::Param(_)) => true,
            _ => self == other,
        }
    }
}

/// A sort of values known only by identity: an alias, a reference, an
/// interface, `none`, a type parameter.
#[derive(Clone, Copy, Debug)]
pub struct OpaqueSort<'m> {
    of: OpaqueOf,
    model: &'m Modelled,
}

impl<'m> OpaqueSort<'m> {
    /// The sort of `of`.
    pub(super) const fn new(of: OpaqueOf, model: &'m Modelled) -> OpaqueSort<'m> {
        OpaqueSort { of, model }
    }

    /// Whether its one value is `none`.
    #[must_use]
    pub const fn is_of_none(self) -> bool {
        matches!(self.of, OpaqueOf::None)
    }

    /// Whether it is a law's type parameter that tells `none` apart, so that the law says
    /// nothing of a sort that holds `none`.
    #[must_use]
    pub fn tells_none(self) -> bool {
        matches!(self.of, OpaqueOf::LawParam(_, _, param) if self.model.tells_none(param))
    }

    /// Its name where it is written as data. Two sorts of one name are one
    /// sort of values.
    #[must_use]
    pub fn written(self) -> String {
        let symbols = self.model.signed().names().symbols();
        match self.of {
            OpaqueOf::Param(_) => "any".to_owned(),
            OpaqueOf::Ref | OpaqueOf::Type | OpaqueOf::Check => "reference".to_owned(),
            OpaqueOf::Interface => "provider".to_owned(),
            OpaqueOf::None => "none".to_owned(),
            OpaqueOf::Alias(of) => symbols.show(of),
            OpaqueOf::Empty(of) => symbols.show(of),
            OpaqueOf::DataParam(_, nth) => format!("parameter {nth}"),
            OpaqueOf::LawParam(of, nth, _) => {
                let of = of.symbol().map(|of| symbols.show(of));
                format!("parameter {nth} of {}", of.unwrap_or_default())
            }
        }
    }

    /// The `nth` value of the sort that a model holds and no known value
    /// is, for reading a model back: none where the sort's values are
    /// only the known ones.
    #[must_use]
    pub fn token(self, nth: u32) -> Option<EvalValue> {
        let opaque = |of| Some(EvalValue::Opaque(Opaque::new(of, nth)));
        match self.of {
            OpaqueOf::Alias(of) => opaque(OpaqueKind::Type(of)),
            OpaqueOf::Interface => opaque(OpaqueKind::Interface),
            OpaqueOf::Ref => opaque(OpaqueKind::Reference),
            OpaqueOf::None => Some(EvalValue::None),
            // Its values only equal or differ, so numbers stand for them, as in a trial.
            OpaqueOf::Param(_) => Some(EvalValue::Num(Rational::from(i128::from(nth)))),
            OpaqueOf::Type
            | OpaqueOf::Check
            | OpaqueOf::Empty(_)
            | OpaqueOf::DataParam(..)
            | OpaqueOf::LawParam(..) => None,
        }
    }
}

/// What a type or a field asks of a text.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AskedOfText(pub(super) RefineId);

/// A value of an opaque sort that the interpreter knows: a node, a type, `none`, an
/// alias's value, an interface's value.
#[derive(Clone, Debug)]
pub struct Token<'m> {
    value: EvalValue,
    of: std::marker::PhantomData<&'m ()>,
}

impl<'m> Token<'m> {
    /// The token of the known `value`.
    pub(super) const fn new(value: EvalValue) -> Token<'m> {
        Token {
            value,
            of: std::marker::PhantomData,
        }
    }

    /// The value, for reading a model back.
    #[must_use]
    pub fn read_back(&self) -> EvalValue {
        self.value.clone()
    }
}

/// What a fresh value stands for: a place at a moment, a const, a hole, a
/// free choice, an event's payload, a step's call or what it gave, a
/// temporal term.
#[derive(Clone, Debug)]
pub struct Entity<'m> {
    atom: Atom,
    input: bool,
    unstated: Option<ReadOpen<'m>>,
    /// The node of the read that first asked for it, and its type.
    at: NodeRef,
    ty: Option<TyId>,
}

impl<'m> Entity<'m> {
    /// The entity of `atom`, first read at `at` as a value of `ty`, an input
    /// where `input`, and where it is a written place, the read no rule states.
    pub(super) const fn new(
        atom: Atom,
        input: bool,
        unstated: Option<ReadOpen<'m>>,
        (at, ty): (NodeRef, Option<TyId>),
    ) -> Entity<'m> {
        Entity {
            atom,
            input,
            unstated,
            at,
            ty,
        }
    }

    /// Its type, none for which of its events a step takes.
    pub(super) const fn ty(&self) -> Option<TyId> {
        self.ty
    }

    /// Why evaluation that reads no run has no value of it, by what it
    /// stands for.
    pub(crate) fn unread(&self) -> NoValue {
        match self.atom.root {
            AtomOf::Local(sym) => NoValue::Unbound(sym),
            AtomOf::Const(_)
            | AtomOf::Event(_)
            | AtomOf::OpArg(..)
            | AtomOf::CallArg(..)
            | AtomOf::Answer(_)
            | AtomOf::Taken
            | AtomOf::Rank(..) => NoValue::Undecided(self.at),
            AtomOf::Undecided(node) => NoValue::Undecided(node),
            AtomOf::Held(root, _) => match root.state_place() {
                Some(_) => NoValue::State,
                None => NoValue::Undecided(self.at),
            },
            AtomOf::Temporal(node) => NoValue::Temporal(node),
            AtomOf::Made(_) | AtomOf::Result(_) => NoValue::State,
        }
    }

    /// The atom it stands for, which a readback reads the solver session's
    /// value of.
    pub(super) const fn atom(&self) -> &Atom {
        &self.atom
    }

    /// The declaration this value comes from, where it is one: the last field it is
    /// read through, else the local, parameter, or const it is.
    pub(crate) fn origin(&self) -> Option<Sym> {
        self.atom.origin()
    }

    /// Whether it is a const of the design, or a part of one: the same value
    /// in every goal and every body that reads it.
    #[must_use]
    pub const fn is_const(&self) -> bool {
        matches!(self.atom.root, AtomOf::Const(_))
    }

    /// Whether it is an input of the step: read before it, or chosen by
    /// the design or the run rather than made by a call.
    #[must_use]
    pub const fn is_input(&self) -> bool {
        self.input
    }

    /// Whether it records whether a rule's call was made in the step.
    #[must_use]
    pub const fn is_made(&self) -> bool {
        matches!(self.atom.root, AtomOf::Made(_))
    }

    /// Whether it is what a place holds after a call of the step wrote it.
    #[must_use]
    pub fn is_written(&self) -> bool {
        self.atom.is_written()
    }

    /// Human-readable label for profiling and tracing dumps.
    #[must_use]
    pub fn profile_label(&self, model: &Modelled) -> String {
        let shown = self.atom.shown(model.signed().names().symbols());
        fair_base::Plainly(&shown).to_string()
    }

    /// Where it is what a place holds after a call of the step wrote it,
    /// the read no rule of the step's calls states, which two models of
    /// the same inputs that give it two values show.
    #[must_use]
    pub fn unstated(&self) -> Option<ReadOpen<'m>> {
        self.unstated.clone()
    }
}

/// What a law a goal is given is of: one std or the design states by its
/// function, or the body of a function or a definition as its calls'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum GivenOf {
    /// The fact at this place in the goal's list.
    Fact(u32),
    /// A refinement the type of what the value stands for asks (`true` when nested under a field or member path).
    Asks(RefineId, bool),
    /// What bounds an undecided value: its `∈` and its `where`.
    Bound,
    /// That a value, or a part of it, is one of the variants its type holds, or of no
    /// arm before its own (`true` where it is said of each member of a collection).
    Held(bool),
    /// That a value is of its type, each part of it too.
    Typed,
    /// What a function, a definition or an op called at the node states
    /// of its result.
    Contract(ReadBy, NodeRef),
    /// An instance of the law.
    Law(Defined),
    /// What a fact of the outside world under the function, which is called at the
    /// node, says of the call.
    Assumed(RuleId, ReadBy, NodeRef),
    /// The rule asked of every input of its function, at the call at the
    /// node its body makes of itself on a shorter value.
    Inductive(RuleId, NodeRef),
    /// What a value the interpreter builds is: a field of the value it is read of,
    /// what a call gave.
    Built,
    /// A rule: one a machine is held to, before the step, or the rule of
    /// an effect called at the node.
    Rule(RuleId, Option<NodeRef>),
    /// A rule that serves the op the step takes, so it says what the step does.
    Serves(RuleId),
    /// What the step taken says.
    Step,
    /// That a value is the one a model the search found gave it.
    Pinned,
}

/// Where a truth a domain is given comes from, in the model whose session
/// gave it.
#[derive(Clone)]
pub struct Given<'m> {
    of: GivenOf,
    /// The value it is of, where it is of one.
    about: Option<Atom>,
    /// Whether it is the law of a body that no call it makes comes back to.
    ends: bool,
    model: &'m Modelled,
}

// One given of one model: the model is compared by where it is.
impl PartialEq for Given<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.of == other.of && self.about == other.about && std::ptr::eq(self.model, other.model)
    }
}

impl Eq for Given<'_> {}

// The model is left out: it is the session's, not the given's.
impl std::fmt::Debug for Given<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Given")
            .field("of", &self.of)
            .field("about", &self.about)
            .finish_non_exhaustive()
    }
}

/// How a reader that proves a goal anew may take what the goal is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Footing {
    /// The design states it, or the step the goal is asked across does.
    Stated,
    /// It says what a function, or a value the interpreter made, is.
    Defines,
    /// It follows from what else is stated, so it is owed a proof.
    Owed,
}

impl<'m> Given<'m> {
    /// How a reader that proves the goal anew may take it.
    #[must_use]
    pub const fn footing(&self) -> Footing {
        match self.of {
            GivenOf::Fact(_)
            | GivenOf::Asks(..)
            | GivenOf::Bound
            | GivenOf::Held(_)
            | GivenOf::Typed
            | GivenOf::Contract(..)
            | GivenOf::Assumed(..)
            | GivenOf::Rule(..)
            | GivenOf::Serves(_)
            | GivenOf::Step
            | GivenOf::Pinned
            | GivenOf::Law(Defined::Rule(_) | Defined::Promised(_)) => Footing::Stated,
            GivenOf::Built
            | GivenOf::Law(Defined::Call(..) | Defined::Through(..) | Defined::Typed(_)) => {
                Footing::Defines
            }
            GivenOf::Law(Defined::Stated(_) | Defined::Course(_)) | GivenOf::Inductive(..) => {
                Footing::Owed
            }
        }
    }

    /// The given `of`, about `about` where it is of one value, of `model`.
    pub(super) const fn new(of: GivenOf, about: Option<Atom>, model: &'m Modelled) -> Given<'m> {
        Given {
            of,
            about,
            ends: false,
            model,
        }
    }

    /// It as the law of a body that no call it makes comes back to, where `ends`.
    pub(super) fn ending(self, ends: bool) -> Given<'m> {
        Given { ends, ..self }
    }

    /// The function of std or the design whose law it is.
    #[must_use]
    pub fn law_of(&self) -> Option<Declared<'m, kind::Fn>> {
        match self.of {
            GivenOf::Law(of) => of
                .symbol()
                .and_then(FnId::of)
                .map(|id| self.model.handle(id)),
            _ => None,
        }
    }

    /// Whether this given comes from a type refinement or contract rather than a rule.
    pub(crate) const fn is_refinement(&self) -> bool {
        matches!(
            self.of,
            GivenOf::Asks(..) | GivenOf::Contract(..) | GivenOf::Typed | GivenOf::Bound
        )
    }

    /// Whether it is what the type of the declaration `of` says, which holds of every value
    /// of it: the type of a value that only holds one of `of` says it of that one.
    pub(crate) fn types_each(&self, of: Sym) -> bool {
        let shapes = self.model.signed().shapes();
        let writes_it =
            matches!(self.of, GivenOf::Asks(refine, _) if shapes.refine_owner(refine) == of);
        let is_its = self.about.as_ref().and_then(Atom::origin) == Some(of);
        self.is_refinement() && (writes_it || is_its)
    }

    /// Whether the goal is stated to rest on it: a rule given in place of the body of
    /// a function, which `via holds_by` names, or what a rule says of a call that the
    /// recursion it is shown over makes.
    #[must_use]
    pub fn leads(&self) -> bool {
        match self.of {
            GivenOf::Law(Defined::Rule(rule)) => {
                self.model.handle::<kind::Rule>(rule).given_law().is_none()
            }
            GivenOf::Inductive(..) => true,
            _ => false,
        }
    }

    /// The rule whose law it is: one the design states of an op with no
    /// body.
    #[must_use]
    pub fn stated_law(&self) -> Option<Declared<'m, kind::Rule>> {
        match self.of {
            GivenOf::Law(of) => (of.symbol().and_then(RuleId::of)).map(|id| self.model.handle(id)),
            _ => None,
        }
    }

    /// Whether it is what a type asks of the value it is of: an input's
    /// refinement or its record's invariant, and not what a call states.
    #[must_use]
    pub const fn asked(&self) -> bool {
        matches!(
            self.of,
            GivenOf::Asks(..) | GivenOf::Held(_) | GivenOf::Typed
        )
    }

    /// Whether this given is what a type says of each member of a collection.
    #[must_use]
    pub const fn is_nested_ask(&self) -> bool {
        matches!(self.of, GivenOf::Asks(_, true) | GivenOf::Held(true))
    }

    /// The fact of the outside world it is.
    #[must_use]
    pub fn assumed_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        match self.of {
            GivenOf::Assumed(rule, ..) => Some(self.model.handle(rule)),
            _ => None,
        }
    }

    /// The rule it is: one the step or the definition taken states, a rule
    /// of a call, or the fact of the outside world.
    #[must_use]
    pub fn stated_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        match self.of {
            GivenOf::Rule(rule, _) | GivenOf::Serves(rule) | GivenOf::Assumed(rule, ..) => {
                Some(self.model.handle(rule))
            }
            _ => None,
        }
    }

    /// What is called, where it is what is stated of a call under it.
    pub(super) fn stated_of(&self) -> Option<ReadBy> {
        match self.of {
            GivenOf::Contract(of, _) | GivenOf::Assumed(_, of, _) => Some(of),
            GivenOf::Law(Defined::Promised(of)) => Some(ReadBy::from(of.of)),
            _ => None,
        }
    }

    /// The function, definition or op whose contract at a call it is, or
    /// which promises it of each of its calls.
    #[must_use]
    pub fn contract_of(&self) -> Option<Declared<'m, Any>> {
        match self.of {
            GivenOf::Contract(of, _) => Some(self.model.handle::<Any>(Sym::from(of))),
            GivenOf::Law(Defined::Promised(of)) => Some(self.model.handle::<Any>(of.of.symbol())),
            _ => None,
        }
    }

    /// The rule of a call it is, or the fact of the outside world.
    #[must_use]
    pub fn called_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        match self.of {
            GivenOf::Rule(rule, Some(_)) | GivenOf::Serves(rule) | GivenOf::Assumed(rule, ..) => {
                Some(self.model.handle(rule))
            }
            _ => None,
        }
    }

    /// Whether it is so of one step or one case alone: a guard, what the step
    /// or a rule of a call in it says, or what a search found.
    #[must_use]
    pub const fn is_of_a_step(&self) -> bool {
        matches!(
            self.of,
            GivenOf::Fact(_)
                | GivenOf::Inductive(..)
                | GivenOf::Rule(..)
                | GivenOf::Serves(_)
                | GivenOf::Step
                | GivenOf::Pinned
        )
    }

    /// What the design states by it, as a message names it: a contract, a rule
    /// or a type. None where it says only what a value is, or is of one step.
    #[must_use]
    pub fn states(&self) -> Option<CitedText<Cited>> {
        let symbols = self.model.signed().names().symbols();
        let cited = |of: Sym| CitedText::new().cite(symbols.path(of));
        match self.of {
            GivenOf::Contract(of, _) => Some(cited(Sym::from(of))),
            GivenOf::Law(Defined::Promised(of)) => Some(cited(of.of.symbol())),
            GivenOf::Assumed(rule, ..) | GivenOf::Law(Defined::Rule(rule)) => {
                Some(cited(rule.symbol()))
            }
            GivenOf::Asks(..) | GivenOf::Bound => Some(match &self.about {
                Some(about) => (CitedText::new().text("the type of ")).then(&about.shown(symbols)),
                None => CitedText::new().text("a type it reads"),
            }),
            GivenOf::Fact(_)
            | GivenOf::Held(_)
            | GivenOf::Typed
            | GivenOf::Law(
                Defined::Stated(_)
                | Defined::Call(..)
                | Defined::Through(..)
                | Defined::Course(_)
                | Defined::Typed(_),
            )
            | GivenOf::Inductive(..)
            | GivenOf::Built
            | GivenOf::Rule(..)
            | GivenOf::Serves(_)
            | GivenOf::Step
            | GivenOf::Pinned => None,
        }
    }

    /// The place in the goal's list of the fact it is, where it is one.
    pub(crate) const fn fact(&self) -> Option<u32> {
        match self.of {
            GivenOf::Fact(place) => Some(place),
            GivenOf::Asks(..)
            | GivenOf::Bound
            | GivenOf::Held(_)
            | GivenOf::Typed
            | GivenOf::Contract(..)
            | GivenOf::Law(_)
            | GivenOf::Assumed(..)
            | GivenOf::Inductive(..)
            | GivenOf::Built
            | GivenOf::Rule(..)
            | GivenOf::Serves(_)
            | GivenOf::Step
            | GivenOf::Pinned => None,
        }
    }

    /// Whether it is the value a question holds a call of what no body gives to.
    #[must_use]
    pub fn is_pinned(&self) -> bool {
        matches!(self.of, GivenOf::Pinned)
    }

    /// Whether this given is kept when filtering by whether call rules and
    /// body-unfolding laws are included.
    #[must_use]
    pub fn is_kept(&self, call_rules: bool, defines: bool) -> bool {
        let says_what_it_does = matches!(self.of, GivenOf::Rule(_, Some(_)) | GivenOf::Serves(_));
        (call_rules || !says_what_it_does)
            && (defines || !matches!(self.of, GivenOf::Law(of) if of.is_body()))
    }

    /// Short origin label for profiling and tracing (e.g. `contract(fn_name)`,
    /// `ask(nested:TypeName)`, `law(fn_name)`).
    #[must_use]
    pub fn profile_label(&self) -> String {
        let symbols = self.model.signed().names().symbols();
        match self.of {
            GivenOf::Fact(_) => "fact".to_owned(),
            GivenOf::Asks(refine, nested) => {
                let owner = self.model.signed().shapes().refine_owner(refine);
                let kind = if nested { "nested" } else { "direct" };
                format!("ask({kind}:{})", symbols.path(owner))
            }
            GivenOf::Bound => "bound".to_owned(),
            GivenOf::Held(_) => "held_variants".to_owned(),
            GivenOf::Typed => "typed".to_owned(),
            GivenOf::Contract(of, _) => {
                format!(
                    "contract({})",
                    symbols.path(fair_names::symbols::Sym::from(of))
                )
            }
            GivenOf::Law(of) => {
                let kind = match of {
                    Defined::Call(..) | Defined::Through(..) => "body_law",
                    Defined::Stated(_) | Defined::Rule(_) => "law",
                    Defined::Promised(_) => "promise",
                    Defined::Course(_) => "course",
                    Defined::Typed(_) => "type_law",
                };
                let of = of.symbol().map(|of| symbols.path(of).to_string());
                format!("{kind}({})", of.unwrap_or_default())
            }
            GivenOf::Assumed(rule, ..) => format!("assumed({})", symbols.path(rule.symbol())),
            GivenOf::Inductive(rule, _) => format!("inductive({})", symbols.path(rule.symbol())),
            GivenOf::Built => "interp_built".to_owned(),
            GivenOf::Rule(rule, _) | GivenOf::Serves(rule) => {
                format!("rule({})", symbols.path(rule.symbol()))
            }
            GivenOf::Step => "step".to_owned(),
            GivenOf::Pinned => "pinned".to_owned(),
        }
    }

    /// Whether it is the law of a body: a model needs only the instances
    /// its search reached, since evaluation computes the call.
    #[must_use]
    pub fn defines(&self) -> bool {
        matches!(self.of, GivenOf::Law(of) if of.is_body())
    }

    /// Whether it is the law of a body that no call it makes comes back to, so that
    /// telling it of each call it leads to comes to an end.
    #[must_use]
    pub const fn ends(&self) -> bool {
        self.ends
    }

    /// Whether it is the law of the test that a value is of a type.
    #[must_use]
    pub fn tests(&self) -> bool {
        matches!(self.of, GivenOf::Law(Defined::Typed(_)))
    }

    /// Whether it is a law of a function no body gives and the checker does
    /// not compute, so that nothing else says what the function gives.
    #[must_use]
    pub fn assumes(&self) -> bool {
        match self.of {
            // What a type says is all that its test is known by.
            GivenOf::Law(Defined::Rule(_)) | GivenOf::Typed => true,
            GivenOf::Law(Defined::Stated(law)) => self.model.assumes(law),
            _ => false,
        }
    }
}

/// A state rule of a machine held back until a candidate model needs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HeldRule<'m> {
    rule: RuleId,
    every: Option<MachineRef<'m>>,
}

impl<'m> HeldRule<'m> {
    /// The rule `rule`, of the one instance a step is asked of.
    pub(super) const fn new(rule: RuleId) -> Self {
        Self { rule, every: None }
    }

    /// The rule `rule`, of every instance of `of`, the machine it stands under.
    pub(super) const fn of_every(rule: RuleId, of: MachineRef<'m>) -> Self {
        let every = Some(of);
        Self { rule, every }
    }

    /// The rules of `start`, each of every instance of the machine it is of,
    /// then of the one that `start` has there. So the rule asked comes last.
    pub(super) fn at_start(start: &Start<'m>) -> Vec<Self> {
        Self::of_each(&start.rules, |of| start.there.contains(&of))
    }

    /// The rules `rules`, each of every instance of the machine it is of, then
    /// of the one there is where `is_there` says so of that machine.
    pub(super) fn of_each(
        rules: &[StartRule<'m>],
        is_there: impl Fn(MachineRef<'m>) -> bool,
    ) -> Vec<Self> {
        let each = rules.iter().flat_map(|given| {
            let every = given.each.map(|of| Self::of_every(given.rule, of));
            let one = given.each.is_none_or(&is_there);
            let one = one.then_some(Self::new(given.rule));
            every.into_iter().chain(one)
        });
        each.collect()
    }

    pub(super) const fn id(self) -> RuleId {
        self.rule
    }

    /// The machine it stands under, where it is of every instance of that.
    pub(super) const fn every(self) -> Option<MachineRef<'m>> {
        self.every
    }
}

/// What a domain's probe of unknown deferred rules decided to activate.
#[derive(Clone, Debug)]
pub enum DeferredAction<'m> {
    /// The model satisfies every deferred rule; no re-solve is needed.
    Satisfied,
    /// Activate these specific conflicting rules and re-solve.
    Activate(Vec<HeldRule<'m>>),
    /// Activate these specific rules, plus the deferred collection-replacement axiom if read.
    ActivateWithReplaced(Vec<HeldRule<'m>>),
    /// Activate the deferred collection-replacement axiom if pending and read, else all unknown rules.
    ActivateReplacedOrAll,
    /// Activate all unknown rules (and the collection-replacement axiom if read) and re-solve.
    ActivateAll,
}

/// What a read the design leaves open is.
#[derive(Clone, Copy, Debug)]
pub(super) enum OpenOf {
    /// A place a call may write whatever it does.
    Reaches(ReachesAll),
    /// A place a call of the step writes, read where no rule of the call
    /// states it.
    Unstated(Callee),
}

/// A read the design leaves open: a place a call may write with no rule
/// pinning it, or a place a call of the step writes read where no rule of
/// the call states it.
#[derive(Clone, Debug)]
pub struct ReadOpen<'m> {
    of: OpenOf,
    /// The place read, as the step reads it before.
    place: Option<Atom>,
    model: &'m Modelled,
}

impl<'m> ReadOpen<'m> {
    /// The read `of`, of `place` where it names one.
    pub(super) const fn new(of: OpenOf, place: Option<Atom>, model: &'m Modelled) -> ReadOpen<'m> {
        ReadOpen { of, place, model }
    }

    /// Why, in a reader's words.
    #[must_use]
    pub fn words(&self) -> CitedText<Cited> {
        let symbols = self.model.signed().names().symbols();
        match self.of {
            OpenOf::Reaches(why) if why.undoes() => CitedText::new().text(
                "the step unwinds, and what that undoes rests on the steps the run took before",
            ),
            OpenOf::Reaches(_) => CitedText::new().text(
                "the solver breaks it only where a call writes a place it may write whatever it does",
            ),
            OpenOf::Unstated(by) => {
                let place =
                    (self.place.as_ref()).map_or_else(CitedText::new, |one| one.shown(symbols));
                (CitedText::new().text("the step's call of "))
                    .cite(symbols.path(by.symbol()))
                    .text(" writes ")
                    .then(&place)
                    .text(", and no rule gives the value it leaves")
            }
        }
    }
}

/// What a call calls, at the types it gives its type parameters where the value of a call
/// rests on those: it is another function at each.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AtTypes<T> {
    pub(super) of: T,
    /// The types, as one tuple: none where the value of a call is the same whatever they
    /// are, and where they are every type of a sort.
    pub(super) types: Option<TyId>,
}

impl<T> AtTypes<T> {
    /// `of`, whatever its type parameters stand for.
    pub(crate) const fn any(of: T) -> AtTypes<T> {
        AtTypes { of, types: None }
    }

    /// What `to` makes of what it calls, at the same types.
    pub(super) fn map<U>(self, to: impl FnOnce(T) -> U) -> AtTypes<U> {
        AtTypes {
            of: to(self.of),
            types: self.types,
        }
    }
}

impl<T: PartialEq> AtTypes<T> {
    /// Whether what is said of it is said of `one` too.
    pub(super) fn covers(&self, one: &AtTypes<T>) -> bool {
        self.of == one.of && (self.types.is_none() || self.types == one.types)
    }
}

impl AtTypes<Sym> {
    /// It, as a message names it: `tells`, `tells[int]`. Types of which none is shown are
    /// left out.
    pub(super) fn cited(self, signed: &SignedFiles) -> CitedText<Cited> {
        let symbols = signed.names().symbols();
        let mut said = CitedText::new().cite(symbols.path(self.of));
        let unshown = signed.types().unshown_param();
        let types = self
            .types
            .and_then(|types| signed.types().ty(types).as_tuple())
            .filter(|types| types.iter().any(|ty| *ty != unshown));
        for (at, ty) in types.into_iter().flatten().enumerate() {
            said = said
                .text(if at == 0 { "[" } else { ", " })
                .then(&signed.types().said(*ty, symbols));
        }
        if types.is_some() {
            said.text("]")
        } else {
            said
        }
    }
}

/// What a callable as one call reads it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CallingOf {
    /// A function, a definition or an op read by its contract, or by its
    /// body where it has one.
    By(AtTypes<ReadBy>),
    /// A function whose value rests on a place it or a function it calls
    /// reads, called at these moments.
    ReadsAt(AtTypes<ReadBy>, Moment, Option<Moment>),
    /// A function the checker computes, or a callable whose body it evaluates.
    Computed(AtTypes<Callable>),
    /// A call a step makes of an effect, at its types where what it gave is read.
    Step(AtTypes<Callee>),
    /// A node's or a type's name read as a value of its type.
    Reflect,
    /// The test that a value is of this type.
    Typed(TyId),
}

impl CallingOf {
    /// The function, definition or op it is by what reads it, where it is
    /// one.
    pub(super) const fn read_by(self) -> Option<ReadBy> {
        match self {
            CallingOf::By(of) | CallingOf::ReadsAt(of, ..) => Some(of.of),
            CallingOf::Computed(_)
            | CallingOf::Step(_)
            | CallingOf::Reflect
            | CallingOf::Typed(_) => None,
        }
    }

    /// The op of an interface it is, and the moments it is read at, where what the op gives
    /// rests on a place.
    pub(super) const fn op_at(self) -> Option<(OpId, Moments)> {
        match self {
            CallingOf::ReadsAt(
                AtTypes {
                    of: ReadBy::Op(op), ..
                },
                now,
                next,
            ) => Some((op, (now, next))),
            _ => None,
        }
    }

    /// The types it is called at, where its value rests on them.
    pub(super) const fn types(self) -> Option<TyId> {
        match self {
            CallingOf::By(of) | CallingOf::ReadsAt(of, ..) => of.types,
            CallingOf::Computed(of) => of.types,
            CallingOf::Step(of) => of.types,
            CallingOf::Reflect | CallingOf::Typed(_) => None,
        }
    }
}

/// How a provider's value is read as its interface's, as [`fair_value::ProvidedValue`] holds
/// it. One value read in two ways is two values.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ProvidedAt {
    /// The provisions it is read through.
    pub(super) through: Provisions,
    /// The provider's type, where a definition that answers for it rests on what that type's
    /// parameters stand for.
    pub(super) ty: Option<TyId>,
}

impl ProvidedAt {
    /// The type as text, none where the interface's value rests on none.
    #[must_use]
    pub fn written(&self, model: &Modelled) -> Option<String> {
        self.ty.map(|ty| named_apart(ty, model))
    }

    /// The interface at its types, as text, of each provision it is read through.
    pub fn interfaces<'m>(&'m self, model: &'m Modelled) -> impl Iterator<Item = String> + 'm {
        let stated = |by: ProvisionId| model.signed().sigs().of(by).ok();
        (self.through.each().filter_map(stated)).map(|sig| named_apart(sig.interface, model))
    }
}

/// `ty` as text that no other type has. A type in words leaves out what its refinements
/// say, so each is named by its place.
fn named_apart(ty: TyId, model: &Modelled) -> String {
    let (types, symbols) = (model.signed().types(), model.signed().names().symbols());
    let mut said = fair_base::Plainly(&types.said(ty, symbols)).to_string();
    for by in types.ty(ty).refines() {
        said = format!("{said} {}", by.index());
    }
    said
}

/// A callable as one call reads it: a function, an op on a value, a step's
/// call. It is the same at every call of it.
#[derive(Clone, Copy, Debug)]
pub struct Calling<'m> {
    of: CallingOf,
    model: &'m Modelled,
}

/// One call of a callable: the callable, and the node of the call, which
/// a reason it has no value is reported at.
#[derive(Clone, Copy, Debug)]
pub struct CallAt<'m> {
    calling: Calling<'m>,
    node: NodeRef,
    /// Whether it is read where a goal may not take it as shown elsewhere that what is passed is
    /// of its type.
    is_unshown: bool,
    /// Whether the step is known not to make it where it is read.
    is_unmade: bool,
}

impl<'m> CallAt<'m> {
    /// The call of `calling` at `node`.
    pub(super) const fn new(calling: Calling<'m>, node: NodeRef) -> CallAt<'m> {
        CallAt {
            calling,
            node,
            is_unshown: false,
            is_unmade: false,
        }
    }

    /// The call, which the step is known not to make where it is read, or may make.
    pub(super) const fn unmade_where(self, is_unmade: bool) -> CallAt<'m> {
        CallAt { is_unmade, ..self }
    }

    /// Whether the step is known not to make it where it is read.
    pub(super) const fn is_unmade(self) -> bool {
        self.is_unmade
    }

    /// The call, read where a goal may take what is passed as shown elsewhere, or may not.
    pub(super) const fn read_where(self, is_unshown: bool) -> CallAt<'m> {
        CallAt { is_unshown, ..self }
    }

    /// Whether a goal may not take it as shown elsewhere that what is passed is of its type.
    pub(super) const fn is_unshown(self) -> bool {
        self.is_unshown
    }

    /// The node of the call.
    pub(crate) const fn node(self) -> NodeRef {
        self.node
    }

    /// The callable it calls.
    #[must_use]
    pub const fn calling(self) -> Calling<'m> {
        self.calling
    }

    /// What the call reads its callable as.
    pub(super) const fn calling_of(self) -> CallingOf {
        self.calling.of
    }

    /// The function, definition or op it calls by what reads it, where it
    /// calls one.
    pub(crate) const fn read_by(self) -> Option<ReadBy> {
        self.calling.of.read_by()
    }

    /// The effect or op a step's call calls, where it is one.
    pub(crate) const fn step_call(self) -> Option<Callee> {
        match self.calling.of {
            CallingOf::Step(callee) => Some(callee.of),
            CallingOf::By(_)
            | CallingOf::ReadsAt(..)
            | CallingOf::Computed(_)
            | CallingOf::Reflect
            | CallingOf::Typed(_) => None,
        }
    }

    /// Why the call, read by its contract alone, has no value the design
    /// states.
    pub(crate) fn unstated(self) -> NoValue {
        match self.read_by() {
            Some(of) => NoValue::Opaque(of.callee().symbol(), self.node),
            None => NoValue::Undecided(self.node),
        }
    }

    /// The effect or op the call calls, as a step's call or by what reads
    /// it, where it calls one.
    pub(crate) fn callee(self) -> Option<Callee> {
        self.step_call()
            .or_else(|| self.read_by().map(ReadBy::callee))
    }

    /// Why whether the step makes the call, or what the call gave, has no
    /// value where no run is read.
    pub(crate) fn unrun(self) -> NoValue {
        match self.callee() {
            Some(_) => NoValue::State,
            None => NoValue::Undecided(self.node),
        }
    }

    /// Why what the call gave has no value where the step does not make it.
    pub(crate) fn unmade(self) -> NoValue {
        match self.callee() {
            Some(callee) => NoValue::Unmade(callee.symbol(), self.node),
            None => NoValue::Undecided(self.node),
        }
    }
}

impl<'m> Calling<'m> {
    /// The callable `of`.
    pub(super) const fn new(of: CallingOf, model: &'m Modelled) -> Calling<'m> {
        Calling { of, model }
    }

    /// The callable in a reader's words.
    #[must_use]
    pub fn cite(self) -> CitedText<Cited> {
        let symbols = self.model.signed().names().symbols();
        match self.of {
            CallingOf::By(of) | CallingOf::ReadsAt(of, ..) => {
                of.map(Sym::from).cited(self.model.signed())
            }
            CallingOf::Computed(of) => of.map(Callable::symbol).cited(self.model.signed()),
            CallingOf::Step(callee) => CitedText::new().cite(symbols.path(callee.of.symbol())),
            CallingOf::Reflect => CitedText::new().text("a name read as a value"),
            CallingOf::Typed(ty) => {
                let ty = self.model.signed().types().said(ty, symbols);
                CitedText::new().text("whether a value is a ").then(&ty)
            }
        }
    }

    /// Its name where it is written as data: the path of what it calls, with
    /// what sets one reading of it apart from another.
    #[must_use]
    pub fn written(self) -> String {
        let symbols = self.model.signed().names().symbols();
        let read_by = |of: ReadBy| match of {
            // The definitions of one op share its path, and are told apart by
            // what provides them, and as which interface.
            ReadBy::Answer(of) => {
                let provision = symbols.owner(of);
                let provider = symbols.show(symbols.owner(provision).symbol());
                let stated = self.model.signed().sigs().of(provision).ok();
                let interface = stated.map(|sig| named_apart(sig.interface, self.model));
                let interface = interface.unwrap_or_default();
                format!("{} of {provider} as {interface}", symbols.show(of))
            }
            ReadBy::Fn(_) | ReadBy::Method(_) | ReadBy::Op(_) => symbols.show(of.symbol()),
        };
        let name = match self.of {
            CallingOf::By(of) => read_by(of.of),
            CallingOf::ReadsAt(of, now, next) => {
                let next = next.map_or_else(String::new, |next| format!(" to{next}"));
                format!("{} read at{now}{next}", read_by(of.of))
            }
            CallingOf::Computed(of) => read_by(ReadBy::from(of.of)),
            CallingOf::Step(callee) => symbols.show(callee.of.symbol()),
            CallingOf::Reflect => "reflected".to_owned(),
            CallingOf::Typed(_) => fair_base::Plainly(&self.cite()).to_string(),
        };
        let Some(types) = self.of.types() else {
            return name;
        };
        format!("{name} for {}", named_apart(types, self.model))
    }

    /// Whether it is another function at each list of sorts, which its name does not say and
    /// no domain is told of its line: an op of an interface at the types it is met at too.
    #[must_use]
    pub fn of_each_sort(self) -> bool {
        match self.of {
            CallingOf::Reflect => true,
            CallingOf::By(AtTypes {
                of: ReadBy::Op(op), ..
            })
            | CallingOf::ReadsAt(
                AtTypes {
                    of: ReadBy::Op(op), ..
                },
                ..,
            ) => {
                let symbols = self.model.signed().names().symbols();
                let of = super::calls::interface_of(self.model, op);
                !symbols.type_params_of(of).is_empty()
            }
            CallingOf::By(_)
            | CallingOf::ReadsAt(..)
            | CallingOf::Computed(_)
            | CallingOf::Step(_)
            | CallingOf::Typed(_) => false,
        }
    }

    /// Whether its value rests on a place, read at the moments of the frame
    /// that calls it, so two callables of one function are two functions.
    #[must_use]
    pub const fn reads_state(self) -> bool {
        matches!(self.of, CallingOf::ReadsAt(..))
    }

    /// Whether it is a function read by its body, which evaluation computes
    /// at its arguments' values, so a domain may hold the body of a call
    /// of it until a model needs it.
    #[must_use]
    pub const fn evaluates_body(self) -> bool {
        matches!(self.of, CallingOf::By(of) if matches!(of.of, ReadBy::Fn(_) | ReadBy::Method(_)))
    }

    /// Its value at `args`, where the checker computes it or evaluates its
    /// body, in a model's search over the design `within` interprets, where
    /// no call is cited: none where it computes none or is of another model.
    #[must_use]
    pub fn compute(self, within: &Interpreted, args: &[EvalValue]) -> Option<EvalValue> {
        if !within.owns(self.model) {
            return None;
        }
        let of = match self.of {
            CallingOf::Computed(of) => of,
            CallingOf::By(of) => match of.of {
                ReadBy::Fn(function) => of.map(|_| Callable::Fn(function)),
                ReadBy::Method(op) => of.map(|_| Callable::Method(op)),
                ReadBy::Answer(_) | ReadBy::Op(_) => return None,
            },
            CallingOf::Typed(ty) => {
                let (at, value) = (said_at(ty, self.model)?, args.first()?.clone());
                let holds = Eval::over(within).tests(value, at, ty).ok()?;
                return Some(EvalValue::Truth(holds));
            }
            CallingOf::ReadsAt(..) | CallingOf::Step(_) | CallingOf::Reflect => return None,
        };
        let at = self.model.signed().names().symbols().node(of.of.symbol())?;
        Eval::over(within).apply_at(of, args, at).ok()
    }
}

/// Why a term has no meaning for a domain.
#[derive(Clone, Debug)]
pub(super) enum Why {
    /// An error of the design the goal rests on.
    Error(Reported),
    /// The checker's own fault: what it read disagrees with the model.
    Fault(CheckerFault),
    /// Evaluation of what the term reads does not compute, for this reason.
    Uncomputed(NoValue),
    /// A declaration the goal reads that has no body.
    NoBody(fair_names::symbols::Sym),
    /// A definition whose provider is not read as the op's interface.
    Unprovided(fair_names::symbols::Sym),
    /// A value left undecided, at the node, inside a body the goal reads
    /// through.
    Nested(NodeRef),
    /// A `send` call written under a quantifier over a collection: read and
    /// not made per member.
    QuantifiedSend(NodeRef, fair_sema::model::flow::UnmadeSend),
    /// A rule that states what a function or an op the goal reads gives,
    /// which the goal is not given.
    Unused(RuleId),
    /// A function or a definition no body gives that promises something of
    /// another the goal reads, which the goal is not given.
    LeftOut(fair_names::symbols::Callable),
    /// An op of an interface, whose promise each provider still has to show, so it does
    /// not show the goal.
    Owed(OpId),
    /// A record or an enum the goal reads that holds itself at types that
    /// grow without end, so its values have no sort, or a function that calls itself at such
    /// types and gives another value at each, so no laws say what it gives at all.
    Grows(fair_names::symbols::Generic),
    /// A type parameter that a call gives a type which shares a value with one its own are told
    /// apart from. What the check shows of the declaration is shown where they share none.
    Shares(Shared),
    /// An effect or an op that a rule of a call names, whose own calls no `do` makes here,
    /// so what it leaves is not read.
    Unlisted(fair_names::symbols::Sym),
    /// What a call leaves or gives that its rules limit, and that none says the value of.
    Unsaid(Atom),
    /// A rule of an interface op's contract could not be read or stated a written
    /// place under a quantifier, so the provider's stay obligation is undecided.
    UnsettledContract(RuleId, Atom),
    /// A start rule for a per-instance machine whose collection starts anew
    /// read an unprimed field of its instance that does not outlive the lifespan.
    NoInstanceBefore(NodeRef),
    /// Reading the goal took all the work the domain has for it, at the node.
    Spent(NodeRef),
}

impl Why {
    /// Why evaluation has no value, for the reason a term has no meaning:
    /// the one conversion from a session's reason to an evaluator's.
    pub(super) fn no_value(self) -> NoValue {
        match self {
            Why::Error(why) => NoValue::Error(why),
            Why::Fault(what) => NoValue::Fault(what),
            Why::Uncomputed(why) => why,
            Why::NoBody(of) | Why::Unprovided(of) | Why::Unlisted(of) => NoValue::Model(of),
            Why::Nested(at)
            | Why::QuantifiedSend(at, _)
            | Why::NoInstanceBefore(at)
            | Why::Spent(at) => NoValue::Undecided(at),
            Why::Unused(rule) | Why::UnsettledContract(rule, _) => NoValue::Model(rule.symbol()),
            Why::LeftOut(by) => NoValue::Model(by.symbol()),
            Why::Owed(op) => NoValue::Model(op.symbol()),
            Why::Grows(of) => NoValue::Model(of.symbol()),
            Why::Shares((param, _)) => NoValue::Model(param.symbol()),
            Why::Unsaid(_) => NoValue::State,
        }
    }
}

/// Why evaluation computed no value, as a reason a term has no meaning:
/// an error it rests on is an error, and the checker's own fault keeps its words.
impl From<NoValue> for Why {
    fn from(why: NoValue) -> Why {
        match why.culprit() {
            Culprit::Erred(error) => Why::Error(error.clone()),
            Culprit::Checker(fault) => Why::Fault(fault),
            Culprit::Range | Culprit::Open => Why::Uncomputed(why),
        }
    }
}

/// Why a term has no meaning: an error of the design, a form the checker
/// cannot read, or a value no rule of the design decides.
#[derive(Clone, Debug)]
pub struct Unmeant<'m> {
    why: Why,
    model: &'m Modelled,
}

/// Why a term has no meaning, classified for the domain's verdict.
#[derive(Clone, Debug)]
pub enum UnmeantKind<'m> {
    /// An error of the design the goal rests on.
    Erred(Reported),
    /// A value evaluation did not compute, bound to its model.
    Uncomputed(fair_sema::model::value::ModelNoValue<'m>),
    /// The checker's own fault, in a reader's words.
    CheckerFault(CitedText<Cited>),
    /// A design reason why the term has no meaning, in a reader's words.
    Unlowered(CitedText<Cited>),
    /// The rules of a call limit a place or its result and none states what that is,
    /// in a reader's words.
    Unsaid(CitedText<Cited>),
    /// What another function promises of one the goal reads, which the goal
    /// was not given: the function, and why in a reader's words.
    LeftOut(Declared<'m, kind::CallableDecl>, CitedText<Cited>),
    /// Reading it took all the work the domain has.
    Spent,
}

impl<'m> Unmeant<'m> {
    /// Why the term has no meaning.
    pub(super) const fn new(why: Why, model: &'m Modelled) -> Unmeant<'m> {
        Unmeant { why, model }
    }

    /// Why evaluation has no value of the term.
    pub(crate) fn no_value(&self) -> NoValue {
        self.why.clone().no_value()
    }

    /// Classifies why the term has no meaning into the outcome the domain acts on.
    #[must_use]
    pub fn into_kind(self) -> UnmeantKind<'m> {
        let words = self.words();
        match self.why {
            Why::Uncomputed(why) => {
                UnmeantKind::Uncomputed(fair_sema::model::value::ModelNoValue::new(self.model, why))
            }
            Why::Error(error) => UnmeantKind::Erred(error),
            Why::Fault(_) => UnmeantKind::CheckerFault(words),
            Why::NoBody(_)
            | Why::Unprovided(_)
            | Why::Nested(_)
            | Why::QuantifiedSend(..)
            | Why::Owed(_)
            | Why::Grows(_)
            | Why::Unlisted(_)
            | Why::Shares(_)
            | Why::UnsettledContract(..)
            | Why::NoInstanceBefore(_) => UnmeantKind::Unlowered(words),
            Why::Unsaid(_) => UnmeantKind::Unsaid(words),
            // A rule under a function is part of what the function promises.
            Why::Unused(rule) => match self.model.handle::<kind::Rule>(rule).callable() {
                Some(under) => UnmeantKind::LeftOut(under, words),
                None => UnmeantKind::Unlowered(words),
            },
            Why::LeftOut(by) => UnmeantKind::LeftOut(self.model.handle(by), words),
            Why::Spent(_) => UnmeantKind::Spent,
        }
    }

    /// Why, in a reader's words.
    #[must_use]
    pub(crate) fn words(&self) -> CitedText<Cited> {
        let symbols = self.model.signed().names().symbols();
        match &self.why {
            Why::Error(_) => CitedText::new().text("it rests on an error"),
            Why::Fault(what) => what.said(symbols),
            Why::Uncomputed(why) => (CitedText::new().text("evaluation does not compute it: "))
                .then(&why.said(self.model.signed())),
            Why::NoBody(of) => CitedText::new()
                .cite(symbols.path(*of))
                .text(", which it reads, has no body"),
            Why::Unprovided(of) => CitedText::new()
                .cite(symbols.path(*of))
                .text(" has a provider that is not read as its op's interface"),
            Why::Nested(_) => CitedText::new().text("a value left undecided in a body it reads"),
            Why::QuantifiedSend(_, unmade) => unmade.said(),
            Why::Unused(rule) => CitedText::new().cite(symbols.path(rule.symbol())).text(
                " states what a function it reads gives, in a form the check does not use here: \
                 state it of each call alone",
            ),
            Why::LeftOut(by) => CitedText::new().cite(symbols.path(by.symbol())).text(
                " promises something of a function it reads, in a form the check does not use \
                 here: state it of that function, in its contract or a rule",
            ),
            Why::Owed(op) => CitedText::new()
                .text("it reads ")
                .cite(symbols.path(op.symbol()))
                .text(
                    ", whose promise each provider has to show, so that promise cannot show this: \
                     state what it rests on of a function that calls no op of an interface",
                ),
            Why::Grows(of) => CitedText::new().cite(symbols.path(of.symbol())).text(
                if Callable::of(of.symbol()).is_some() {
                    " calls itself at a type that grows each time and tests a value for it, so \
                     what it gives has no end the check can read"
                } else {
                    " holds itself at a type that grows each time, so its values have no end the \
                     check can read"
                },
            ),
            Why::Shares((param, told)) => CitedText::new()
                .cite(symbols.path(param.symbol()))
                .text(" is given a type that shares a value with ")
                .then(&self.model.signed().types().said(*told, symbols))
                .text(
                    ", and what is stated of a call it reads is shown where the two share no \
                     value: state it of a function over that type",
                ),
            Why::Unlisted(of) => CitedText::new()
                .text("a rule names ")
                .cite(symbols.path(*of))
                .text(
                    ", which makes calls of its own, so what it leaves is read only where a `do` \
                     makes it: list it in the `do` of what calls it",
                ),
            // A rule names a place that a call leaves as one after the step, whichever call it is.
            Why::Unsaid(left) => {
                let left = left.at(Moment::After).shown(symbols);
                (CitedText::new().text("its rules limit ").then(&left))
                    .text(" and none says what that is: say it by ")
                    .then(&left)
                    .text(
                        " := … or :∈ T, or state one outcome that they allow in a rule graded \
                         `may`",
                    )
            }
            Why::UnsettledContract(rule, place) => {
                let place = place.at(Moment::After).shown(symbols);
                CitedText::new()
                    .cite(symbols.path(rule.symbol()))
                    .text(" does not settle when ")
                    .then(&place)
                    .text(" stays as it was")
            }
            Why::NoInstanceBefore(_) => CitedText::new().text(
                "the collection starts anew when the lifespan ends, so an instance has nothing \
                 that it was",
            ),
            Why::Spent(_) => CitedText::new().text("reading it takes more work than one goal may"),
        }
    }
}
