//! Which values of one type are values of another, as the forms of the two
//! say, stated once: the one meaning of `x ∈ T`, of a value the interpreter
//! knows and of a domain's alike, and how a value that is one is read as a
//! value of the other type.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::layout::LaidOut;
use fair_names::symbols::{Generic, Group as _, VariantId};
use fair_syntax::NodeRef;
use fair_terms::Logic;
use fair_types::kind::{Base, RefTy, RefValue, TyForm, TyId, kinds};
use fair_types::num::Shared;
use fair_types::provide::Provisions;
use fair_value::{CheckerFault, Interim, NoValue, Value};

use super::forms::known_of;
use super::handles::{ArmOf, PartOf, Why};
use super::session::{Meaning, Meant, Session};
use super::sorts::{LaidArm, Shape};
use super::theory::World;

/// The type that a value is asked to be of.
#[derive(Clone, Copy)]
pub(super) struct Asked {
    ty: TyId,
    by: AskedBy,
}

/// What asks a value to be of a type, which says when it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AskedBy {
    /// A test: a use may give a type parameter any type.
    Test,
    /// A reading of a value as the type. A type parameter is a type of its own, no value of
    /// which is one of another.
    Reading,
    /// The arm of a sum, which holds a value as it is: the reading gives no other value.
    Arm,
}

impl From<TyId> for Asked {
    fn from(ty: TyId) -> Asked {
        Asked {
            ty,
            by: AskedBy::Test,
        }
    }
}

impl Asked {
    /// The arm `ty` of a sum.
    const fn arm(ty: TyId) -> Asked {
        let by = AskedBy::Arm;
        Asked { ty, by }
    }

    /// The type `ty` that a value is read as.
    const fn read(ty: TyId) -> Asked {
        let by = AskedBy::Reading;
        Asked { ty, by }
    }

    /// The type `ty` of a part, asked in the same way.
    const fn part(self, ty: TyId) -> Asked {
        Asked { ty, ..self }
    }

    /// The type `ty` that a value is read as, once it is told to be one so asked.
    const fn told(self, ty: TyId) -> Asked {
        match self.by {
            AskedBy::Test | AskedBy::Reading => Asked::read(ty),
            AskedBy::Arm => Asked::arm(ty),
        }
    }
}

/// How the values of one type are among those of another, where neither is
/// a refinement: which of them are, and what of a value it rests on.
enum Kin {
    /// Each one is, as it is.
    Each,
    /// Each one is, a provider's read as a value of the interface through these.
    Provides(Box<Provisions>),
    /// None is.
    Never,
    /// Those with no fraction are.
    Whole,
    /// Neither type says.
    Unsaid,
    /// It is `none`, which the other holds.
    None,
    /// `none` is, of an optional, and no other.
    Absent,
    /// What an optional holds is, of this type, and `none` is not.
    Held(TyId),
    /// `none` is, and what the one optional holds where the other holds it.
    HeldBoth(TyId, TyId),
    /// It is where it is one of what the other, an optional, holds.
    OfHeld(TyId),
    /// A sum's is where the value at its arm is.
    AtArm(Vec<TyId>),
    /// It is where it is of an arm of the other, a sum.
    OfArm(Vec<TyId>),
    /// A list or a set is where each member, of the first type, is of the second.
    Members(TyId, TyId),
    /// A map is where each key and each value it holds is: the types of its keys and of the
    /// other's, then the types of what each holds.
    Pairs((TyId, TyId), (TyId, TyId)),
    /// It is where it is one of these variants, any where there are none,
    /// and each of its parts is.
    Parts(Option<Vec<VariantId>>),
    /// A record is, that takes its fields from the other, where each field is.
    Taken,
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// How the values of `own` are among those of `ty`: the one match over
    /// the forms of the two.
    fn kin(&self, own: TyId, asked: impl Into<Asked>) -> Result<Kin, Why> {
        let Asked { ty, by } = asked.into();
        let signed = self.model.signed();
        let (types, symbols) = (signed.types(), signed.names().symbols());
        let taken = |records: (_, _)| match LaidOut::found(signed.names().layouts(), records.0) {
            Some(Ok(fields)) if fields.taken(records.1).next().is_some() => Ok(Kin::Taken),
            Some(Ok(_)) => Ok(Kin::Never),
            Some(Err(why)) => Err(Why::Error(why.clone())),
            None => Err(Why::Fault(CheckerFault::FiniteDomain)),
        };
        // A value of a reference or of an interface does not say what it names or what provides it.
        let by_type = || match signed.reads_each(own, ty) {
            Some(true) => Kin::Each,
            Some(false) => Kin::Never,
            None => Kin::Unsaid,
        };
        Ok(match (types.kind(own), types.kind(ty)) {
            (TyForm::Error(kinds::Error(why)), _) | (_, TyForm::Error(kinds::Error(why))) => {
                return Err(Why::Error(why.clone()));
            }
            (TyForm::Optional(kinds::Optional(held)), _) if *held == ty => Kin::Held(*held),
            // A type parameter may stand for any type.
            (TyForm::Param(_), _) | (_, TyForm::Param(_)) if by == AskedBy::Test => Kin::Unsaid,
            (TyForm::Optional(kinds::Optional(held)), TyForm::Optional(kinds::Optional(of))) => {
                Kin::HeldBoth(*held, *of)
            }
            (TyForm::Optional(_), TyForm::None(_)) => Kin::Absent,
            (TyForm::Optional(kinds::Optional(held)), _) => Kin::Held(*held),
            (TyForm::None(_), TyForm::Optional(_)) => Kin::None,
            (_, TyForm::Optional(kinds::Optional(of))) => Kin::OfHeld(*of),
            (TyForm::Sum(kinds::Sum(arms)), _) => Kin::AtArm(arms.to_vec()),
            (_, TyForm::Sum(kinds::Sum(arms))) => Kin::OfArm(arms.to_vec()),
            _ if by == AskedBy::Arm && !signed.share_as_is(own, ty) => Kin::Never,
            (TyForm::Ref(_), TyForm::Ref(_)) | (TyForm::Met(_), TyForm::Met(_)) => by_type(),
            (_, TyForm::Met(_)) => {
                (signed.provided(own, ty)).map_or(Kin::Never, |by| Kin::Provides(Box::new(by)))
            }
            (TyForm::Met(_), _) => match signed.provided(ty, own) {
                Some(_) => Kin::Unsaid,
                None => Kin::Never,
            },
            (TyForm::Base(_), TyForm::Base(_)) => match types.ty(own).shares_values(ty) {
                Shared::Always => Kin::Each,
                Shared::Whole => Kin::Whole,
                Shared::Never => Kin::Never,
            },
            (TyForm::Record(had), TyForm::Record(asked)) if had.of == asked.of => Kin::Parts(None),
            (TyForm::Record(had), TyForm::Record(asked)) => taken((had.of, asked.of))?,
            (TyForm::Enum(had), TyForm::Enum(asked)) if had.of == asked.of => {
                let held = |ty| (types.ty(ty).held_variants()).map_err(Why::Error);
                Kin::Parts(match (held(own)?, held(ty)?) {
                    (_, None) => None,
                    (Some(had), Some(asked)) if had.iter().all(|one| asked.contains(one)) => None,
                    (_, Some(asked)) => Some(asked.to_vec()),
                })
            }
            // A variant's own type gives its enum no type arguments.
            (TyForm::Enum(of), TyForm::Arm(kinds::ArmOf(variant)))
            | (TyForm::Arm(kinds::ArmOf(variant)), TyForm::Enum(of))
                if symbols.enum_of(*variant) == Some(of.of) && !of.args.is_empty() =>
            {
                Kin::Unsaid
            }
            (TyForm::Enum(had), TyForm::Arm(kinds::ArmOf(variant)))
                if symbols.enum_of(*variant) == Some(had.of) =>
            {
                Kin::Parts(Some(vec![*variant]))
            }
            (TyForm::Arm(kinds::ArmOf(variant)), TyForm::Enum(_))
                if types.ty(ty).holds_variant(*variant, symbols) =>
            {
                Kin::Each
            }
            (TyForm::Listed(had), TyForm::Listed(asked)) if had.kind == asked.kind => {
                Kin::Members(had.of, asked.of)
            }
            (TyForm::Map(had), TyForm::Map(asked)) => {
                Kin::Pairs((had.key, asked.key), (had.value, asked.value))
            }
            (TyForm::Tuple(kinds::Tuple(had)), TyForm::Tuple(kinds::Tuple(asked)))
                if had.len() == asked.len() =>
            {
                Kin::Parts(None)
            }
            // A template is text, char for char, and no text says what holes it has.
            (TyForm::Ref(had), TyForm::Base(kinds::BaseOf(Base::Chars(_))))
                if had.value() == RefValue::Text =>
            {
                Kin::Each
            }
            (TyForm::Base(kinds::BaseOf(Base::Chars(_))), TyForm::Ref(asked))
                if asked.value() == RefValue::Text =>
            {
                Kin::Unsaid
            }
            // A condition is a truth expression, so its values are bools.
            (TyForm::Ref(of), TyForm::Base(kinds::BaseOf(Base::Bool)))
            | (TyForm::Base(kinds::BaseOf(Base::Bool)), TyForm::Ref(of))
                if of.value() == RefValue::Truth =>
            {
                Kin::Each
            }
            // Two types of other forms share no value.
            _ => Kin::Never,
        })
    }

    /// Whether the types alone say that a value of `own` is one of the type `asked`,
    /// or that none is: neither where it rests on the value.
    fn settled(&mut self, own: TyId, asked: impl Into<Asked>) -> Result<Option<bool>, Why> {
        self.settled_within(own, asked.into(), &mut Vec::new())
    }

    /// The same, read of the parts of a value of each pair of types `around`.
    fn settled_within(
        &mut self,
        own: TyId,
        by: Asked,
        around: &mut Vec<(TyId, TyId)>,
    ) -> Result<Option<bool>, Why> {
        let (own, ty) = (self.resolved(own), self.resolved(by.ty));
        let signed = self.model.signed();
        let (had, asked) = (signed.types().unrefined(own), signed.types().unrefined(ty));
        if had == asked {
            let said = signed.said_of(ty);
            return Ok((said.among.is_empty() && said.refines.is_empty()).then_some(true));
        }
        let mut part = |s: &mut Self, held, of| s.settled_within(held, by.part(of), around);
        let holds = match self.kin(had, by.part(asked))? {
            Kin::Each | Kin::Provides(_) | Kin::None => Some(true),
            Kin::Never => Some(false),
            Kin::Whole | Kin::Unsaid | Kin::Absent | Kin::Taken => None,
            Kin::Parts(among) => {
                let holder = signed.types().ty(had).holder().and_then(Generic::of);
                let grows = holder.is_some_and(|of| signed.grows(of));
                // A type that holds itself, or types without end, rests on the value.
                if grows || around.contains(&(had, asked)) {
                    return Ok(None);
                }
                around.push((had, asked));
                let arms = self.arms_met((had, by.part(asked)), among.as_deref(), around);
                around.pop();
                let (met, all, all_settled) = arms?;
                if met.is_empty() && all > 0 {
                    Some(false)
                } else if all_settled {
                    Some(true)
                } else {
                    None
                }
            }
            Kin::Held(held) => part(self, held, asked)?.filter(|all| !all),
            Kin::OfHeld(of) => part(self, had, of)?,
            Kin::HeldBoth(held, of) | Kin::Members(held, of) => {
                part(self, held, of)?.filter(|all| *all)
            }
            Kin::Pairs(keys, held) => {
                let both = [keys, held].map(|(had, asked)| part(self, had, asked));
                let [keys, held] = both;
                (keys? == Some(true) && held? == Some(true)).then_some(true)
            }
            Kin::AtArm(arms) => {
                let each = arms.iter().map(|arm| part(self, *arm, asked));
                let each = each.collect::<Result<Vec<_>, Why>>()?;
                let first = each.first().copied().flatten();
                first.filter(|_| each.iter().all(|one| *one == first))
            }
            Kin::OfArm(arms) => {
                let each = arms.iter().map(|arm| part(self, had, *arm));
                let each = each.collect::<Result<Vec<_>, Why>>()?;
                if each.contains(&Some(true)) {
                    Some(true)
                } else {
                    (each.iter().all(|one| *one == Some(false))).then_some(false)
                }
            }
        };
        // What refines the type tested for may leave out any value of it.
        Ok(holds.filter(|all| !all || asked == ty))
    }

    /// Whether a value of `own` that is read as one of `ty` may be another value, or hold
    /// another as a part, than it was: read of the parts of each pair of types `around`.
    fn may_give_another(
        &mut self,
        own: TyId,
        ty: TyId,
        around: &mut Vec<(TyId, TyId)>,
    ) -> Result<bool, Why> {
        let (own, ty) = (self.resolved(own), self.resolved(ty));
        let signed = self.model.signed();
        let (had, asked) = (signed.types().unrefined(own), signed.types().unrefined(ty));
        if had == asked || around.contains(&(had, asked)) {
            return Ok(false);
        }
        let parts = match self.kin(had, Asked::read(asked))? {
            Kin::Never | Kin::None | Kin::Absent => return Ok(false),
            Kin::Each | Kin::Provides(_) | Kin::Whole | Kin::Unsaid | Kin::Taken => {
                return Ok(matches!(self.kin(had, Asked::arm(asked))?, Kin::Never));
            }
            Kin::Held(held) => vec![(held, asked)],
            Kin::OfHeld(of) => vec![(had, of)],
            Kin::HeldBoth(held, of) | Kin::Members(held, of) => vec![(held, of)],
            Kin::Pairs(keys, held) => vec![keys, held],
            Kin::AtArm(arms) => arms.into_iter().map(|arm| (arm, asked)).collect(),
            Kin::OfArm(arms) => arms.into_iter().map(|arm| (had, arm)).collect(),
            Kin::Parts(among) => {
                let holder = signed.types().ty(had).holder().and_then(Generic::of);
                if holder.is_some_and(|of| signed.grows(of)) {
                    return Ok(true);
                }
                let mut each = Vec::new();
                for (arm, parts) in self.arms_shared((had, asked), among.as_deref())? {
                    for (part, of) in parts {
                        each.push((self.part_at(had, arm, part)?.1, of));
                    }
                }
                each
            }
        };
        around.push((had, asked));
        let mut any = false;
        for (held, of) in parts {
            any = any || self.may_give_another(held, of, around)?;
        }
        around.pop();
        Ok(any)
    }

    /// The arms that `own` shares with the type `by`, as [`Self::arms_shared`] has them, at
    /// which some value of `own` may be of it, with how many it shares in all and whether
    /// every arm and part is settled to hold.
    fn arms_met(
        &mut self,
        (own, by): (TyId, Asked),
        among: Option<&[VariantId]>,
        around: &mut Vec<(TyId, TyId)>,
    ) -> Result<(Vec<LaidArm>, usize, bool), Why> {
        let shared = self.arms_shared((own, by.ty), among)?;
        let (all, mut met, mut all_settled) = (shared.len(), Vec::new(), among.is_none());
        for (arm, parts) in shared {
            let mut meets = true;
            for (part, of) in &parts {
                let (_, held) = self.part_at(own, arm, *part)?;
                let settled = self.settled_within(held, by.part(*of), around)?;
                meets &= settled != Some(false);
                all_settled &= settled == Some(true);
            }
            if meets {
                met.push((arm, parts));
            }
        }
        Ok((met, all, all_settled))
    }

    /// That `value` is a value of the type `asked`: `x ∈ T`.
    pub(super) fn in_type(
        &mut self,
        value: &Meant<'m, W>,
        asked: impl Into<Asked>,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let by: Asked = asked.into();
        let (own, ty) = (self.resolved(value.ty), self.resolved(by.ty));
        if own == ty {
            return self.meets_type(value, ty, at, w);
        }
        let truth_ty = self.truth_ty()?;
        let types = self.model.signed().types();
        if let TyForm::Refined(kinds::Refined { of, by: refine }) = types.kind(ty) {
            let under = self.in_type(value, by.part(*of), at, w);
            return self.joined(
                Logic::And,
                under,
                |s, w| {
                    let read = s.narrowed_by(value.clone(), by.told(*of), at, w)?;
                    // Its own condition tests for it: of a value not known, that goes on
                    // without end, so the test is held as one that a law states.
                    if W::TESTS_TYPES && read.whole().is_none() && s.refining.contains(refine) {
                        if !s.tests_types(ty) {
                            return Err(Why::from(NoValue::Unread(ty)));
                        }
                        let read = s.value(read, w)?;
                        let test = s.type_test(read, ty, at, w)?;
                        return Meant::answer(test, truth_ty, w);
                    }
                    s.refined(*refine, read, w)
                },
                truth_ty,
                w,
            );
        }
        let own = types.unrefined(own);
        let value = value.clone().retyped(own);
        if own == ty {
            return self.meets_type(&value, ty, at, w);
        }
        // What the type says leaves out a condition being read, which a test does not.
        if value.whole().is_none()
            && !self.is_read_now(ty)
            && self.is_told_by_type(own, by.part(ty))?
            && self.one_sort(own, ty)?
        {
            let value = value.retyped(ty);
            if w.reads_by_law() {
                return self.says_all(&value, ty, at, w);
            }
            return self.meets_type(&value, ty, at, w);
        }
        let known = |holds| Ok(known_of(Value::Truth(holds), truth_ty));
        let by = by.part(ty);
        match self.kin(own, by)? {
            Kin::Each | Kin::Provides(_) | Kin::None => known(true),
            Kin::Never => known(false),
            Kin::Whole => self.is_whole(value, w),
            Kin::Unsaid => match (value.whole(), self.model.signed().types().kind(ty)) {
                (Some(node @ Value::Node(_)), TyForm::Ref(RefTy::Kind(_) | RefTy::Name(_))) => {
                    known(node.is_of(self.model.signed(), ty)?)
                }
                _ => Err(Why::from(NoValue::Unread(ty))),
            },
            Kin::Absent => {
                let present = self.optional_is(value, own, w)?;
                Self::negate_truth(present, truth_ty, w)
            }
            Kin::Held(_) => {
                let present = self.optional_is(value.clone(), own, w);
                let held = |s: &mut Self, w: &mut W| {
                    let held = s.optional_part(value, own, w)?;
                    s.in_type(&held, by, at, w)
                };
                self.joined(Logic::And, present, held, truth_ty, w)
            }
            Kin::HeldBoth(_, of) => {
                let present = self.optional_is(value.clone(), own, w);
                let held = |s: &mut Self, w: &mut W| {
                    let held = s.optional_part(value, own, w)?;
                    s.in_type(&held, by.part(of), at, w)
                };
                self.joined(Logic::Implies, present, held, truth_ty, w)
            }
            Kin::OfHeld(of) => self.in_type(&value, by.part(of), at, w),
            Kin::AtArm(arms) => match value.placed() {
                Some(was) => self.in_type(was, by, at, w),
                None => self.in_type_at_arm(&value, &arms, by, at, w),
            },
            Kin::OfArm(arms) => self.is_of_any(&value, (by, &arms), at, w),
            // Where no member may be of the other type, it is one where it has no member.
            Kin::Members(held, of) if self.has_none_known(&value, held, by.part(of))? => {
                self.is_empty(value, at, w)
            }
            Kin::Members(_, of) => self.members_in_type(&value, by.part(of), at, w),
            Kin::Pairs((key, as_key), (held, as_held))
                if self.has_none_known(&value, key, by.part(as_key))?
                    || self.has_none_known(&value, held, by.part(as_held))? =>
            {
                self.is_empty(value, at, w)
            }
            Kin::Pairs(_, (_, held)) => self.pairs_in_type(&value, (by, held), at, w),
            Kin::Parts(among) => self.parts_in_type(&value, (by, among.as_deref()), at, w),
            Kin::Taken => self.fields_in_type(&value, by, at, w),
        }
    }

    /// That each field of the record type `by` holds in `value`, of a record that takes from it,
    /// a value of the type it has there.
    fn fields_in_type(
        &mut self,
        value: &Meant<'m, W>,
        by: Asked,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (own, truth_ty) = (value.ty, self.truth_ty()?);
        let mut all = known_of(Value::Truth(true), truth_ty);
        for field in self.fields_of(by.ty)? {
            let (had, asked) = (self.field_ty(field, own)?, self.field_ty(field, by.ty)?);
            let asked = by.part(asked);
            if self.settled(had, asked)? != Some(true) {
                let of = |s: &mut Self, w: &mut W| {
                    let read = s.read_field(value.clone(), field, own, w)?;
                    s.in_type(&read, asked, at, w)
                };
                all = self.joined(Logic::And, Ok(all), of, truth_ty, w)?;
            }
        }
        Ok(all)
    }

    /// That `value`, of no sum, is of one of the `arms` of the sum `by`.
    fn is_of_any(
        &mut self,
        value: &Meant<'m, W>,
        (by, arms): (Asked, &[TyId]),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let mut any = known_of(Value::Truth(false), truth_ty);
        for arm in arms {
            let arm = by.part(*arm);
            if self.settled(value.ty, arm)? != Some(false) {
                let of = |s: &mut Self, w: &mut W| s.in_type(value, arm, at, w);
                any = self.joined(Logic::Or, Ok(any), of, truth_ty, w)?;
            }
        }
        Ok(any)
    }

    /// That `value`, at an arm of a sum, is of none of the arms `before` it.
    pub(super) fn is_of_none(
        &mut self,
        value: &Meant<'m, W>,
        before: &[TyId],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let mut none = known_of(Value::Truth(true), truth_ty);
        for arm in before {
            let of = |s: &mut Self, w: &mut W| {
                let is = s.in_type(value, Asked::arm(*arm), at, w)?;
                Self::negate_truth(is, truth_ty, w)
            };
            none = self.joined(Logic::And, Ok(none), of, truth_ty, w)?;
        }
        Ok(none)
    }

    /// Whether the interpreter does not know the members of `value`, each of `held`, and the
    /// types alone say that none is of `asked`.
    fn has_none_known(
        &mut self,
        value: &Meant<'m, W>,
        held: TyId,
        asked: Asked,
    ) -> Result<bool, Why> {
        Ok(value.whole().is_none() && self.settled(held, asked)? == Some(false))
    }

    /// The list, the set or the map of `ty` that holds nothing.
    fn emptied(&mut self, ty: TyId) -> Meaning<'m, W> {
        let none = match &*self.shape(ty)? {
            Shape::List(_) => Value::List(Vec::new().into()),
            Shape::Set(_) => Value::Set(BTreeSet::new()),
            Shape::Map(..) => Value::Map(BTreeMap::new()),
            _ => return Err(Why::Fault(CheckerFault::UnexpectedForm)),
        };
        Ok(known_of(none, ty))
    }

    /// That the list, the set or the map `value` holds nothing.
    fn is_empty(&mut self, value: Meant<'m, W>, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        let none = self.emptied(value.ty)?;
        let same = self.equal(value, none, at, w)?;
        Meant::answer_truth(same, self.truth_ty()?, w)
    }

    /// Whether what the type asked says of its values tells which values of `own` are its: the
    /// two are one type but for what refines them and the types they are made of.
    fn is_told_by_type(&self, own: TyId, by: Asked) -> Result<bool, Why> {
        let (own, ty) = (self.resolved(own), self.resolved(by.ty));
        let types = self.model.signed().types();
        let (had, asked) = (types.unrefined(own), types.unrefined(ty));
        if had == asked {
            return Ok(true);
        }
        let each = |had: &[TyId], asked: &[TyId]| -> Result<bool, Why> {
            for (had, asked) in had.iter().zip(asked) {
                if !self.is_told_by_type(*had, by.part(*asked))? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        match self.kin(had, by.part(asked))? {
            Kin::Each => Ok(true),
            Kin::Members(had, asked) | Kin::HeldBoth(had, asked) => each(&[had], &[asked]),
            Kin::Pairs(keys, held) => each(&[keys.0, held.0], &[keys.1, held.1]),
            Kin::Parts(_) => match (types.kind(had), types.kind(asked)) {
                (TyForm::Record(had), TyForm::Record(asked)) => each(&had.args, &asked.args),
                (TyForm::Enum(had), TyForm::Enum(asked)) => each(&had.args, &asked.args),
                (TyForm::Tuple(kinds::Tuple(had)), TyForm::Tuple(kinds::Tuple(asked))) => {
                    each(had, asked)
                }
                // An enum and the type of one variant of it.
                _ => Ok(true),
            },
            Kin::Provides(_)
            | Kin::Never
            | Kin::Whole
            | Kin::Unsaid
            | Kin::None
            | Kin::Absent
            | Kin::Held(_)
            | Kin::OfHeld(_)
            | Kin::AtArm(_)
            | Kin::OfArm(_)
            | Kin::Taken => Ok(false),
        }
    }

    /// That the ratio `value` has no fraction.
    fn is_whole(&mut self, value: Meant<'m, W>, w: &mut W) -> Meaning<'m, W> {
        let (own, truth_ty) = (value.ty, self.truth_ty()?);
        self.folded_truth(
            [value],
            truth_ty,
            |[known]| match known {
                Value::Num(num) => Ok(num.as_int().is_some()),
                _ => Err(NoValue::Unread(own)),
            },
            |s, [value], w| {
                let (int, ratio) = (w.int_sort(), w.ratio_sort());
                let value = s.value(value, w)?;
                let whole = w.whole_part(value.clone(), &ratio, &int);
                let whole = w.inject(whole, &int, &ratio);
                Ok(w.equal(whole, value, &ratio))
            },
            w,
        )
    }

    /// The arms of `arms` the known `value`, of a sum of them, may be at: a
    /// value says no arm of its own.
    fn arms_of_known(&self, value: &Value, arms: &[TyId]) -> Result<Vec<TyId>, Why> {
        let mut at = Vec::new();
        for arm in arms {
            let arm = self.resolved(*arm);
            if value.is_of(self.model.signed(), arm)? {
                at.push(arm);
            }
        }
        Ok(at)
    }

    /// That `value`, of a sum of `arms`, is a value of the type `ty`: the value at the
    /// arm it is at is one.
    fn in_type_at_arm(
        &mut self,
        value: &Meant<'m, W>,
        arms: &[TyId],
        ty: Asked,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (sum, truth_ty) = (value.ty, self.truth_ty()?);
        if let Some(known) = value.whole() {
            let mut said: Option<Meant<'m, W>> = None;
            for arm in self.arms_of_known(known, arms)? {
                let there = Meant::known(Interim::from(known.clone()), arm);
                let holds = self.in_type(&there, ty, at, w)?;
                // Two arms that differ of it leave it unread.
                if let Some(said) = &said
                    && (said.known_truth()?.is_none()
                        || said.known_truth()? != holds.known_truth()?)
                {
                    return Err(Why::from(NoValue::Unread(sum)));
                }
                said = Some(holds);
            }
            return said.ok_or_else(|| Why::from(NoValue::Unread(sum)));
        }
        let mut any = known_of(Value::Truth(false), truth_ty);
        for (nth, arm) in arms.iter().enumerate() {
            let settled = self.settled(*arm, ty)?;
            if settled == Some(false) {
                continue;
            }
            let of = |s: &mut Self, w: &mut W| {
                let is = s.sum_is(value.clone(), sum, nth, w)?;
                if settled == Some(true) {
                    return Ok(is);
                }
                let there = |s: &mut Self, w: &mut W| {
                    let there = s.sum_part(value.clone(), sum, nth, w)?;
                    s.in_type(&there, ty, at, w)
                };
                s.joined(Logic::And, Ok(is), there, truth_ty, w)
            };
            any = self.joined(Logic::Or, Ok(any), of, truth_ty, w)?;
        }
        Ok(any)
    }

    /// That each member of the list or the set `value` is a value of the type `ty`.
    fn members_in_type(
        &mut self,
        value: &Meant<'m, W>,
        ty: Asked,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let of = self.element_of(value.ty)?;
        let of = self.resolved(of);
        let known = value.known_members().map(|members| {
            let each = members.into_iter().cloned().map(Interim::from);
            each.map(|member| Meant::known(member, of)).collect()
        });
        let written = || {
            let parts = value.listed()?.iter();
            Some(parts.map(|part| part.meant.clone()).collect())
        };
        let members: Option<Vec<Meant<'m, W>>> = known.or_else(written);
        if let Some(members) = members {
            let mut all = known_of(Value::Truth(true), truth_ty);
            for member in members {
                let is = |s: &mut Self, w: &mut W| s.in_type(&member, ty, at, w);
                all = self.joined(Logic::And, Ok(all), is, truth_ty, w)?;
            }
            return Ok(all);
        }
        let over = self.over_whole(value, w)?;
        let scope = self.plain_scope(at);
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, &[], w, |s, w| {
                let member = members
                    .first()
                    .ok_or(Why::Fault(CheckerFault::MalformedTerm))?;
                let member = Meant::answer(member.clone(), of, w)?;
                s.in_type(&member, ty, at, w)?.into_truth(w)
            })
        };
        let every = w.every(over, 1, &mut each);
        Meant::answer_truth(every, truth_ty, w)
    }

    /// That each key of the map `value` is one of the map type `ty`'s, and
    /// what it holds at each is of the type `held`.
    fn pairs_in_type(
        &mut self,
        value: &Meant<'m, W>,
        (ty, held): (Asked, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let (had, asked) = (self.shape(value.ty)?, self.shape(ty.ty)?);
        let (Shape::Map(own_key, own_held), Shape::Map(key, _)) = (&*had, &*asked) else {
            return Err(Why::Fault(CheckerFault::UnexpectedForm));
        };
        let (own_key, own_held) = (*own_key, *own_held);
        let (key, held) = (ty.part(*key), ty.part(held));
        let pair = |s: &mut Self, one: Meant<'m, W>, there: Meant<'m, W>, w: &mut W| {
            let of_key = s.in_type(&one, key, at, w);
            let of_held = |s: &mut Self, w: &mut W| s.in_type(&there, held, at, w);
            s.joined(Logic::And, of_key, of_held, truth_ty, w)
        };
        if let Some(Value::Map(pairs)) = value.whole() {
            let (own_key, own_held) = (self.resolved(own_key), self.resolved(own_held));
            let mut all = known_of(Value::Truth(true), truth_ty);
            for (one, there) in pairs {
                let one = Meant::known(Interim::from(one.clone()), own_key);
                let there = Meant::known(Interim::from(there.clone()), own_held);
                let is = |s: &mut Self, w: &mut W| pair(s, one, there, w);
                all = self.joined(Logic::And, Ok(all), is, truth_ty, w)?;
            }
            return Ok(all);
        }
        let map = self.value(value.clone(), w)?;
        let (keys, sort) = self.map_keys(map.clone(), own_key, w)?;
        let over = w.over_collection(keys, &sort);
        let scope = self.plain_scope(at);
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, &[], w, |s, w| {
                let one = members
                    .first()
                    .ok_or(Why::Fault(CheckerFault::MalformedTerm))?;
                let there = s.map_get(map.clone(), one.clone(), own_held, w)?;
                let there = Meant::answer(there, s.resolved(own_held), w)?;
                let one = Meant::answer(one.clone(), s.resolved(own_key), w)?;
                pair(s, one, there, w)?.into_truth(w)
            })
        };
        let every = w.every(over, 1, &mut each);
        Meant::answer_truth(every, truth_ty, w)
    }

    /// The arms `ty` shares with the type `own` of one declaration or
    /// length, but for a variant not in `among`: each with the type of each
    /// of its parts in `ty`.
    fn arms_shared(
        &mut self,
        (own, ty): (TyId, TyId),
        among: Option<&[VariantId]>,
    ) -> Result<Vec<LaidArm>, Why> {
        let (had, asked) = (self.shape(own)?, self.shape(ty)?);
        // An enum that carries nothing has arms and no parts.
        let (Shape::Data { .. }, Shape::Data { arms, .. }) = (&*had, &*asked) else {
            return Ok(Vec::new());
        };
        let held = |arm: &ArmOf| match (arm, among) {
            (ArmOf::Variant(variant), Some(among)) => among.contains(variant),
            _ => true,
        };
        Ok(arms.iter().filter(|(arm, _)| held(arm)).cloned().collect())
    }

    /// What `read` gives of the parts of a value of `own` as those of `ty`,
    /// unread where a part of it asks the same of an unknown value again: a
    /// type that holds itself has no end of parts.
    fn part_by_part<T>(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        read: impl FnOnce(&mut Self) -> Result<T, Why>,
    ) -> Result<T, Why> {
        let both = (value.ty, ty);
        if value.whole().is_none() && self.parting.contains(&both) {
            return Err(Why::from(NoValue::Unread(ty)));
        }
        self.parting.push(both);
        let read = read(self);
        self.parting.pop();
        read
    }

    /// That `value` is one of the variants `among`, any where there are
    /// none, and that each of its parts is of the type `ty` gives that part.
    fn parts_in_type(
        &mut self,
        value: &Meant<'m, W>,
        (by, among): (Asked, Option<&[VariantId]>),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (own, ty, truth_ty) = (value.ty, by.ty, self.truth_ty()?);
        // Where no value of the one type is of the other, no part is read.
        if self.settled(own, by)? == Some(false) {
            return Ok(known_of(Value::Truth(false), truth_ty));
        }
        let mut all = match among {
            Some(among) => {
                let among = self.among(value, among, own, w)?;
                Meant::answer_truth(among, truth_ty, w)?
            }
            None => known_of(Value::Truth(true), truth_ty),
        };
        let arms = self.arms_shared((own, ty), among)?;
        let alone = self.arms_shared((own, ty), None)?.len() == 1;
        for (arm, parts) in arms {
            let mut rest = Vec::new();
            for (part, asked) in parts {
                let (_, had) = self.part_at(own, arm, part)?;
                let asked = by.part(asked);
                if self.settled(had, asked)? != Some(true) {
                    rest.push((part, asked));
                }
            }
            if rest.is_empty() {
                continue;
            }
            let each = |s: &mut Self, w: &mut W| {
                s.part_by_part(value, ty, |s| {
                    let mut all = known_of(Value::Truth(true), truth_ty);
                    for (part, asked) in rest {
                        let of = |s: &mut Self, w: &mut W| {
                            let read = s.read_part(value.clone(), own, (arm, part), w)?;
                            s.in_type(&read, asked, at, w)
                        };
                        all = s.joined(Logic::And, Ok(all), of, truth_ty, w)?;
                    }
                    Ok(all)
                })
            };
            let there = |s: &mut Self, w: &mut W| {
                if alone {
                    return each(s, w);
                }
                let is = s.is_at_arm(value.clone(), own, arm, w);
                s.joined(Logic::Implies, is, each, truth_ty, w)
            };
            all = self.joined(Logic::And, Ok(all), there, truth_ty, w)?;
        }
        Ok(all)
    }

    /// `value`, which a test, a guard or a pattern says is one of `to`,
    /// read as a value of `to`.
    pub(super) fn narrowed(
        &mut self,
        value: Meant<'m, W>,
        to: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.narrowed_by(value, Asked::read(to), at, w)
    }

    /// The same, of a value that is one as `by` asks.
    fn narrowed_by(
        &mut self,
        value: Meant<'m, W>,
        by: Asked,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (from, to) = (self.resolved(value.ty), self.resolved(by.ty));
        let types = self.model.signed().types();
        let (had, asked) = (types.unrefined(from), types.unrefined(to));
        if had == asked {
            return Ok(value.retyped(to));
        }
        let (declared, store_at) = (value.declared, value.store_at);
        let value = value.retyped(had);
        // What tells that it is one has read what a type parameter is.
        let mut read = match self.kin(had, by.part(asked))? {
            Kin::Each => self.fitted_to(value, asked, w)?,
            Kin::Provides(by) => self.provided_value(value, &by, (had, asked), w)?,
            Kin::Never => return Err(Why::Fault(CheckerFault::UnexpectedForm)),
            Kin::Unsaid => match (types.kind(had), types.kind(asked)) {
                (TyForm::Ref(_), TyForm::Ref(_)) => value.retyped(asked),
                _ => return Err(Why::from(NoValue::Unread(asked))),
            },
            Kin::Whole => self.folded(
                [value],
                asked,
                |[known]| Ok(known.clone()),
                |s, [value], w| {
                    let (int, ratio) = (w.int_sort(), w.ratio_sort());
                    let value = s.value(value, w)?;
                    Ok(w.whole_part(value, &ratio, &int))
                },
                w,
            )?,
            Kin::None => self.optional_made(None, asked, w)?,
            Kin::Absent => known_of(Value::None, asked),
            Kin::Held(_) => {
                let held = self.optional_part(value, had, w)?;
                self.narrowed_by(held, by.part(asked), at, w)?
            }
            Kin::OfHeld(of) => {
                let held = self.narrowed_by(value, by.part(of), at, w)?;
                self.optional_made(Some(held), asked, w)?
            }
            Kin::AtArm(arms) => match value.placed() {
                Some(was) if self.settled(was.ty, by.part(asked))? != Some(false) => {
                    self.narrowed_by(was.clone(), by.part(asked), at, w)?
                }
                _ => self.narrowed_at_arm(value, &arms, by.part(asked), at, w)?,
            },
            Kin::OfArm(arms) => self.at_first_arm(&value, (asked, &arms), None, at, w)?,
            // A value of one sort with the type asked is held there as it is.
            Kin::HeldBoth(..) | Kin::Members(..) | Kin::Pairs(..) | Kin::Parts(_)
                if self.one_sort(had, asked)? =>
            {
                value
            }
            // Where no value it may hold is of the other type, it holds none.
            Kin::HeldBoth(held, of) if self.has_none_known(&value, held, by.part(of))? => {
                self.optional_made(None, asked, w)?
            }
            Kin::Members(held, of) if self.has_none_known(&value, held, by.part(of))? => {
                self.emptied(asked)?
            }
            Kin::Pairs((key, as_key), (held, as_held))
                if self.has_none_known(&value, key, by.part(as_key))?
                    || self.has_none_known(&value, held, by.part(as_held))? =>
            {
                self.emptied(asked)?
            }
            Kin::HeldBoth(_, of) => {
                let present = self.optional_is(value.clone(), had, w)?;
                let some = |s: &mut Self, w: &mut W| {
                    let held = s.optional_part(value, had, w)?;
                    let held = s.narrowed_by(held, by.part(of), at, w)?;
                    s.optional_made(Some(held), asked, w)
                };
                let some = self.case_of(present, some, w)?;
                let otherwise = known_of(Value::Truth(true), self.truth_ty()?);
                let none = |s: &mut Self, w: &mut W| s.optional_made(None, asked, w);
                let none = self.case_of(otherwise, none, w)?;
                let mut cases = [some, none].into_iter();
                self.first_holding(asked, true, |_, _| cases.next().map(Ok), w)?
            }
            Kin::Members(_, of) => {
                let one = |s: &mut Self, one, w: &mut W| s.narrowed_by(one, by.part(of), at, w);
                self.elements_read(&value, asked, at, one, w)?
            }
            Kin::Pairs((_, key), (_, held)) => {
                let key = |s: &mut Self, one, w: &mut W| s.narrowed_by(one, by.part(key), at, w);
                let held = |s: &mut Self, one, w: &mut W| s.narrowed_by(one, by.part(held), at, w);
                self.pairs_read(value, asked, at, (key, held), w)?
            }
            Kin::Parts(among) => {
                self.narrowed_parts(&value, (by.part(asked), among.as_deref()), at, w)?
            }
            Kin::Taken => {
                let mut fields = Vec::new();
                for field in self.fields_of(asked)? {
                    let read = self.read_field(value.clone(), field, had, w)?;
                    let of = self.field_ty(field, asked)?;
                    fields.push((field, self.narrowed_by(read, by.part(of), at, w)?));
                }
                self.record_made(asked, fields, w)?
            }
        };
        read.declared = read.declared.or(declared);
        read.store_at = read.store_at.or(store_at);
        Ok(read.retyped(to))
    }

    /// `value`, of a sum of `arms`, read as `to` at the arm it is at.
    fn narrowed_at_arm(
        &mut self,
        value: Meant<'m, W>,
        arms: &[TyId],
        to: Asked,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let sum = value.ty;
        if let Some(known) = value.whole() {
            for arm in self.arms_of_known(known, arms)? {
                let there = Meant::known(Interim::from(known.clone()), arm);
                let is = self.in_type(&there, to, at, w)?;
                if is.known_truth()? == Some(true) {
                    return self.narrowed_by(there, to, at, w);
                }
            }
            return Err(Why::from(NoValue::Unread(sum)));
        }
        let mut reached = Vec::new();
        for (nth, arm) in arms.iter().enumerate() {
            if self.settled(*arm, to)? != Some(false) {
                reached.push(nth);
            }
        }
        if let [nth] = reached[..] {
            let there = self.sum_part(value, sum, nth, w)?;
            return self.narrowed_by(there, to, at, w);
        }
        let mut reached = reached.into_iter();
        let next = |s: &mut Self, w: &mut W| {
            let nth = reached.next()?;
            let there = |s: &mut Self, w: &mut W| {
                let there = s.sum_part(value.clone(), sum, nth, w)?;
                s.narrowed_by(there, to, at, w)
            };
            let is = s.sum_is(value.clone(), sum, nth, w);
            Some(is.and_then(|is| s.case_of(is, there, w)))
        };
        self.first_holding(to.ty, false, next, w)
    }

    /// `value`, of no sum, read as a value of the sum `to` at the first of its `arms` that it is
    /// of, so that two values of a sum that are one value are at one arm. Where it is of none as
    /// it is, it is at the first that it is read as another value of. Where `known` is the place
    /// of one, it is of that one.
    pub(super) fn at_first_arm(
        &mut self,
        value: &Meant<'m, W>,
        (to, arms): (TyId, &[TyId]),
        known: Option<usize>,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let mut takes: Vec<(usize, Asked, bool)> = Vec::new();
        let order = self.model.signed().arm_order(arms);
        let as_it_is = order.iter().map(|&nth| (nth, Asked::arm(arms[nth])));
        let as_another = order.iter().map(|&nth| (nth, Asked::read(arms[nth])));
        for (nth, arm) in as_it_is.chain(as_another) {
            // The same reading of the value tells no more of it.
            if takes.iter().any(|(taken, ..)| *taken == nth)
                && !self.may_give_another(value.ty, arm.ty, &mut Vec::new())?
            {
                continue;
            }
            let is = if known == Some(nth) {
                Some(true)
            } else {
                self.settled(value.ty, arm)?
            };
            if is != Some(false) {
                takes.push((nth, arm, is.is_some()));
            }
            if is == Some(true) {
                break;
            }
        }
        let made = |s: &mut Self, nth: usize, arm: Asked, w: &mut W| {
            let there = s.narrowed_by(value.clone(), arm, at, w)?;
            // A known value stands at the sum as it is.
            if there.whole().is_some() && known.is_none() {
                return Ok(there.retyped(to));
            }
            s.sum_made(nth, to, there, w)
        };
        if let [(nth, arm, _)] = takes[..] {
            return made(self, nth, arm, w);
        }
        let covers = takes.last().is_some_and(|(.., is_of)| *is_of);
        let is_as_it_is = takes.iter().all(|(_, arm, _)| arm.by == AskedBy::Arm);
        let always = known_of(Value::Truth(true), self.truth_ty()?);
        let mut takes = takes.into_iter();
        let next = |s: &mut Self, w: &mut W| {
            let (nth, arm, is_of) = takes.next()?;
            let is = if is_of {
                Ok(always.clone())
            } else {
                s.in_type(value, arm, at, w)
            };
            Some(is.and_then(|is| s.case_of(is, |s, w| made(s, nth, arm, w), w)))
        };
        let placed = self.first_holding(to, covers, next, w)?;
        Ok(if is_as_it_is {
            placed.placed_from(value.clone())
        } else {
            placed
        })
    }

    /// `value` read as a value of `to`, of the same declaration or length,
    /// made of each of its parts so read, at the variant of `among` it is.
    fn narrowed_parts(
        &mut self,
        value: &Meant<'m, W>,
        (by, among): (Asked, Option<&[VariantId]>),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (own, to) = (value.ty, by.ty);
        let (arms, _, _) = self.arms_met((own, by), among, &mut Vec::new())?;
        let made = |s: &mut Self, arm: ArmOf, parts: &[(PartOf, TyId)], w: &mut W| {
            s.part_by_part(value, to, |s| {
                let mut each = Vec::with_capacity(parts.len());
                for (part, of) in parts {
                    let read = s.read_part(value.clone(), own, (arm, *part), w)?;
                    each.push(s.narrowed_by(read, by.part(*of), at, w)?);
                }
                s.made_at(to, arm, each, w)
            })
        };
        if let [(arm, parts)] = &arms[..] {
            return made(self, *arm, parts, w);
        }
        let mut arms = arms.iter();
        let next = |s: &mut Self, w: &mut W| {
            let (arm, parts) = arms.next()?;
            let is = s.is_at_arm(value.clone(), own, *arm, w);
            Some(is.and_then(|is| s.case_of(is, |s, w| made(s, *arm, parts, w), w)))
        };
        self.first_holding(to, false, next, w)
    }
}
