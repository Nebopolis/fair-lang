//! Binders, patterns, coercions, membership and the type-shaped reads of
//! a value: what holds of each member of a domain, what a pattern takes,
//! a value read as another type, the fields and arms of data, and what a
//! type asks of a value.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use fair_base::Decimal;
use fair_lang_base::{Rational, Reported};
use fair_syntax::NodeRef;

use crate::env::Binds;
use fair_names::symbols::{
    FieldId, Generic, Group as _, Holder, OfHolder as _, Sym, UnitId, VariantId,
};
use fair_terms::{
    Arm, Binder, Binding, Constructed, Domain, ExpandDomain, Form, Keyed, KnownDomain, LocalRef,
    Logic, MemberIn, Operation, Pat, PatNum, PatRef, TermRef, Test, Viewed, Written, expand_domain,
};
use fair_types::asks::RefineId;
use fair_types::fit::{Coercion, Wrap, coercion};
use fair_types::kind::{ArmPattern, TyId};
use fair_types::ways::{ListValues, Plain};
use fair_value::{
    CheckerFault, Common, EvalValue, ExtremeOrder, Interim, KeyOrder, NoValue, Value, counted,
    extreme, first_by, imaged, in_order, mapped, summed,
};

use super::atom::Atom;
use super::case::Seen;
use super::compared::{Compares, ReadOver};
use super::fold::{Case, Fold, all_known};
use super::forms::{UndecidedBounds, known_of};
use super::handles::{
    ArmOf, CallAt, Calling, CallingOf, Given, GivenOf, OpaqueOf, PartOf, Token, Why,
};
use super::parts::unread;
use super::picks::{Picks, PicksOf};
use super::session::{
    BoundLocals, CallReading, Framing, Keeps, LocalBound, LongRanges, Meaning, Meant, Opening,
    Opens, ReadAt, Repr, Session, Truthful, TypeIs,
};
use super::sorts::{FamilyOf, LaidArm, Shape};
use super::theory::World;
use super::truths::{self, Reach, join_truths};
use super::tuples::{By, Narrow, Tuples};

/// Whether a member is taken, and the value of each key of the order of
/// it, each with whether it runs down.
type KeyedMember<T, V> = (Option<T>, Vec<(V, bool)>);

/// What a binder's reads say of one tuple of known members: a read of
/// neither a known value nor a reason it has none, a tuple the filter
/// rejects, or what each read gave of it.
enum Tuple {
    Unknown,
    Rejected,
    Taken(Vec<Result<Value, NoValue>>),
}

/// What a pattern is matched against: the type and the node of its subject.
#[derive(Clone, Copy)]
pub(super) struct Against {
    pub(super) ty: TyId,
    pub(super) at: NodeRef,
}

impl Against {
    /// The term `t`'s value.
    pub(super) fn of(t: TermRef<'_>) -> Against {
        Against {
            ty: t.ty(),
            at: t.at(),
        }
    }
}

/// What a binder ranges over, before the domain is handed it.
enum Members<'m, W: World<'m>> {
    /// Members written out, each read, as the type of a member and the
    /// type of the set they are written as.
    Items(Vec<Meant<'m, W>>, TyId, TyId),
    /// The members of a list or a set, with the collection's atom where it names a place.
    Collection(Meant<'m, W>, Option<Atom>),
    /// The values of a type.
    OfType(TyId),
    /// The numbers from the first to the second.
    Range(Meant<'m, W>, Meant<'m, W>),
}

/// What the domain was handed of the members of a binder.
struct Handed<'m, W: World<'m>> {
    /// Each member handed as an item, with the meaning it was written from.
    known: Vec<(W::Value, Meant<'m, W>)>,
    /// What the scope of a body read of one member leaves around: its
    /// calls, where the members were handed as items, each read by the
    /// body of its own.
    keeps: Keeps,
}

/// How a binder's body is read of one member: the frame it opens and the
/// locals it binds.
pub(super) struct MemberScope<'m, W: World<'m>> {
    head: Opening<'m, W>,
    locals: Vec<(LocalRef<'m>, TyId)>,
    at: NodeRef,
    /// The members the domain was handed as items, each with the meaning
    /// it was written from.
    known: Vec<(W::Value, Meant<'m, W>)>,
    /// What the scope leaves in the scope around: the calls the body makes
    /// stay where it is read once per member handed out as items.
    keeps: Keeps,
}

impl<'m, W: World<'m>> MemberScope<'m, W> {
    /// The scope where a member the domain hands the body is its known
    /// value where it is one of `handed`.
    fn knowing(self, handed: Handed<'m, W>) -> Self {
        MemberScope {
            known: handed.known,
            keeps: handed.keeps,
            ..self
        }
    }

    /// The place of each of `members` among those the domain was handed,
    /// the first where two are one: none where it was handed none of them.
    fn places(&self, members: &[W::Value]) -> Option<Box<[usize]>> {
        let place = |member| self.known.iter().position(|(known, _)| known == member);
        (!members.is_empty())
            .then(|| members.iter().map(place).collect())
            .flatten()
    }

    /// The member `member` of type `ty`, as the meaning it was written
    /// from where every item handed as it knows the same structure,
    /// else as the domain's answer.
    fn meant(&self, member: &W::Value, ty: TyId, w: &W) -> Meaning<'m, W> {
        let mut written = (self.known.iter())
            .filter(|(written, _)| written == member)
            .map(|(_, value)| value);
        match written.next() {
            Some(first) if written.all(|other| first.knows_as(other)) => {
                Ok(first.clone().retyped(ty))
            }
            Some(_) | None => Meant::answer(member.clone(), ty, w),
        }
    }
}

/// The least or greatest of `kept` for a known binder, none where a keyed
/// member has no whole value.
fn known_extremum(
    binder: &Binder<Viewed<'_>>,
    kept: Vec<(Option<Value>, Vec<Value>)>,
    key_orders: &[KeyOrder],
    order: ExtremeOrder,
) -> Option<Value> {
    match binder {
        Binder::Value { .. } => {
            let bodies = kept
                .into_iter()
                .filter_map(|(_, each)| each.into_iter().next());
            Some(extreme(bodies, order))
        }
        Binder::ByKeys { .. } => Some(first_by(keyed_members(kept)?, key_orders, order)),
    }
}

/// Each member `kept` with its keys: none where one has no whole value.
fn keyed_members(kept: Vec<(Option<Value>, Vec<Value>)>) -> Option<Vec<(Value, Vec<Value>)>> {
    kept.into_iter()
        .map(|(member, keys)| Some((member?, keys)))
        .collect()
}

/// The place among `vars` of the variable whose field `t` reads, the
/// field, and the term it is read of, where `t` is `v.f`.
fn field_of_var<'m>(
    t: TermRef<'m>,
    vars: &[LocalRef<'m>],
) -> Option<(usize, FieldId, TermRef<'m>)> {
    let Form::Op(Operation::Field(field, of)) = t.form() else {
        return None;
    };
    let Form::Local(local) = of.form() else {
        return None;
    };
    let place = vars.iter().position(|var| *var == local)?;
    Some((place, field, of))
}

/// The values of a binder's known members, where each is known whole.
type WholeMembers = Option<Arc<[Value]>>;

/// How many times a binder over every value of a type is read at a case whose
/// values it meets as it is read.
const AGAIN: usize = 16;

/// A `∀` or a `∃` over every value of a type.
struct OfEvery<'a, 'm> {
    /// The term of the binder.
    t: TermRef<'m>,
    /// Whether it is a `∀`.
    is_every: bool,
    ty: TyId,
    filter: Option<TermRef<'m>>,
    body: TermRef<'m>,
    /// Its variables.
    vars: &'a [LocalRef<'m>],
}

impl<'a, 'm> OfEvery<'a, 'm> {
    /// The binder `binder` of `t`, over every value of `ty`: none where it is
    /// neither a `∀` nor a `∃`.
    fn of(t: TermRef<'m>, binder: &'a Binder<Viewed<'m>>, ty: TyId) -> Option<OfEvery<'a, 'm>> {
        let (quant, vars, _, filter) = binder_common(binder);
        let (Binder::Value { body, .. }, Binding::Every | Binding::Some) = (binder, quant) else {
            return None;
        };
        Some(OfEvery {
            t,
            is_every: matches!(quant, Binding::Every),
            ty,
            filter,
            body: *body,
            vars,
        })
    }
}

/// The values a variable of a `∀` or a `∃` over every value of a type was
/// given, none of which settles it alone.
#[derive(Default)]
struct Tried {
    at: BTreeSet<EvalValue>,
    /// What its terms then had for values.
    seen: Seen,
    /// Those it had no answer at, with why.
    failed: Vec<(EvalValue, Why)>,
}

impl Tried {
    /// Those of `ty` its terms had for values that it was not given.
    fn met(&self, case: &super::case::Case<'_>, ty: TyId) -> Vec<EvalValue> {
        let mut met = case.of_type(ty, &self.seen.values);
        met.retain(|one| !self.at.contains(one));
        met
    }
}

/// The read of a binder whose conjuncts narrow the tuples it reads: a
/// tuple a conjunct of it is false of is one the filter rejects, whose
/// body is false and settles nothing, or whose body `p ⇒ q` holds.
#[derive(Clone, Copy)]
enum Narrows<'m> {
    /// The filter.
    Filter(TermRef<'m>),
    /// The body of a `∃` or a `count` with no filter.
    Body(TermRef<'m>),
    /// The premise `p` of the body `p ⇒ q` of a `∀` with no filter.
    Premise(TermRef<'m>, TermRef<'m>),
}

impl<'m> Narrows<'m> {
    /// The read of `binder` that narrows its tuples, where one does.
    fn of(binder: &Binder<Viewed<'m>>) -> Option<Narrows<'m>> {
        let (quant, _, _, filter) = binder_common(binder);
        if let Some(filter) = filter {
            return Some(Narrows::Filter(filter));
        }
        let Binder::Value { body, .. } = binder else {
            return None;
        };
        match quant {
            Binding::Some | Binding::Count => Some(Narrows::Body(*body)),
            Binding::Every => {
                let Form::Op(Operation::Logic(Logic::Implies, [premise, then])) = body.form()
                else {
                    return None;
                };
                Some(Narrows::Premise(premise, then))
            }
            Binding::Each | Binding::Least | Binding::Greatest | Binding::Sum => None,
        }
    }

    /// Its conjuncts.
    fn conjuncts(self) -> Vec<TermRef<'m>> {
        match self {
            Narrows::Filter(t) | Narrows::Body(t) | Narrows::Premise(t, _) => t.conjuncts(),
        }
    }
}

/// The members a binder walks, each known.
enum Pool {
    /// Members listed.
    Listed(Vec<Interim>),
    /// The ints from the first to the second, each made as it is read.
    Ints(i128, i128),
}

impl Pool {
    /// How many members there are, the most a walk counts where there are more.
    fn len(&self) -> usize {
        match self {
            Pool::Listed(members) => members.len(),
            Pool::Ints(low, high) if low > high => 0,
            Pool::Ints(low, high) => {
                let count = high.saturating_sub(*low).saturating_add(1);
                usize::try_from(count).unwrap_or(usize::MAX)
            }
        }
    }

    /// The member at the place `nth`.
    fn get(&self, nth: usize) -> Option<Interim> {
        match self {
            Pool::Listed(members) => members.get(nth).cloned(),
            Pool::Ints(low, high) => {
                let n = low.checked_add(i128::try_from(nth).ok()?)?;
                (n <= *high).then(|| Interim::from(Value::Num(Rational::from(n))))
            }
        }
    }
}

/// What a binder reads of each tuple of its known members its walk gives:
/// its variables, each bound to its member, its filter and its reads, and
/// of a tuple of which each conjunct the walk read held, the conjuncts of
/// the read `narrows` the walk did not read, where it read one.
struct Plan<'a, 'm> {
    vars: &'a [LocalRef<'m>],
    known: Pool,
    filter: Option<TermRef<'m>>,
    reads: Vec<TermRef<'m>>,
    narrows: Option<Narrows<'m>>,
    left: Vec<TermRef<'m>>,
}

impl<'m> Plan<'_, 'm> {
    /// The filter and the reads of a tuple, where `held` says whether each
    /// conjunct the walk read of it held.
    fn reads(&self, held: bool) -> (Option<Read<'m, '_>>, Vec<Read<'m, '_>>) {
        let mut filter = self.filter.map(Read::Term);
        let mut each: Vec<Read<'m, '_>> = self.reads.iter().copied().map(Read::Term).collect();
        if !held {
            return (filter, each);
        }
        match (self.narrows, each.first_mut()) {
            (Some(Narrows::Filter(_)), _) => filter = Some(Read::All(&self.left)),
            (Some(Narrows::Body(_)), Some(body)) => *body = Read::All(&self.left),
            (Some(Narrows::Premise(_, then)), Some(body)) => *body = Read::Then(&self.left, then),
            (Some(Narrows::Body(_) | Narrows::Premise(..)), None) | (None, _) => {}
        }
        (filter, each)
    }
}

/// A term a binder reads of a tuple, or what is left of it where the walk
/// found each conjunct it read of the tuple true.
#[derive(Clone, Copy)]
enum Read<'m, 'a> {
    Term(TermRef<'m>),
    /// The conjunction of these, true where there is none.
    All(&'a [TermRef<'m>]),
    /// `p ⇒ q`, of the conjunction `p` of these.
    Then(&'a [TermRef<'m>], TermRef<'m>),
}

fn binder_common<'a, 'm>(
    binder: &'a Binder<Viewed<'m>>,
) -> (
    Binding,
    &'a [LocalRef<'m>],
    &'a Domain<Viewed<'m>>,
    Option<TermRef<'m>>,
) {
    match binder {
        Binder::Value {
            quant,
            vars,
            over,
            filter,
            ..
        } => (*quant, vars, over, *filter),
        Binder::ByKeys {
            gives,
            vars,
            over,
            filter,
            ..
        } => (gives.quant(), vars, over, *filter),
    }
}

/// What a binder kept of each member it read, with the value of the
/// member, what a `∀` or a `∃` joined, and the order of its keys.
type KeptReads<'a> = (
    Vec<(Option<Value>, Vec<Value>)>,
    Result<bool, NoValue>,
    &'a [KeyOrder],
);

fn key_order(desc: bool) -> KeyOrder {
    if desc {
        KeyOrder::Descending
    } else {
        KeyOrder::Ascending
    }
}

fn extreme_order(greatest: bool) -> ExtremeOrder {
    if greatest {
        ExtremeOrder::Greatest
    } else {
        ExtremeOrder::Least
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The binder `binder` of the term `t`: every, some, count, each,
    /// least, greatest, and the keyed extremes.
    pub(super) fn binder(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (quant, _, over, filter) = binder_common(binder);
        if let (Binding::Some, Binder::Value { body, .. }) = (quant, binder)
            && self.head().reading == CallReading::Make
            && self.model.names_calls(t)
            && let Some(frames) = self.listed_frames(t, binder, w)?
        {
            return self.one_of(t, frames, (filter, *body), w);
        }
        let members = self.members_of(over, w)?;
        let Some(gathered) = self.diverted.take() else {
            return self.over_members(t, binder, &members, w);
        };
        // What is gathered of a member means nothing outside the binder, so it is asked of each.
        let of_each = self.gathered_of_each(t, binder, &members, w);
        self.diverted = Some(Vec::new());
        let meant = self.over_members(t, binder, &members, w);
        let of_each = self.truth_or_failed(of_each, w);
        self.diverted = Some(gathered.into_iter().chain([of_each]).collect());
        meant
    }

    /// That what [`Self::divert_pinned`] gathers of each member the binder `binder` of
    /// `t` reads holds, of its body only where its filter takes the member.
    fn gathered_of_each(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let (_, vars, _, filter) = binder_common(binder);
        let bodies: Vec<TermRef<'m>> = match binder {
            Binder::Value { body, .. } => vec![*body],
            Binder::ByKeys { keys, .. } => keys.iter().map(|(key, _)| *key).collect(),
        };
        let (over, known) = self.ranging(members, true, t.at(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            let holds = self.in_member_read(&scope, members, w, |s, w| {
                s.diverted = Some(Vec::new());
                let (taken, of_filter) = s.of_taken(filter, w, |s, w| {
                    let of_filter = s.diverted.replace(Vec::new()).unwrap_or_default();
                    for body in bodies.iter().copied() {
                        let _ = s.meant(body, w);
                    }
                    of_filter
                });
                let of_body = truths::all(s.diverted.take().unwrap_or_default(), w);
                let of_body = Self::vacuously(true, taken, of_body, w);
                truths::all(of_filter.into_iter().chain([of_body]).collect(), w)
            });
            self.truth_or_failed(holds, w)
        };
        Ok(w.every(over, vars.len(), &mut each))
    }

    /// What the binder `binder` of `t` gives over `members`.
    fn over_members(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (quant, vars, _, filter) = binder_common(binder);
        let folded = self.folded_binder(t, binder, members, w);
        let known = folded.map(|folded| Meant::known(Interim::from(folded), t.ty()));
        known.or_ask(|| match binder {
            Binder::Value { body, .. } => match quant {
                Binding::Every => self.tested(t, (vars, filter, *body), members, true, w),
                Binding::Some => self.tested(t, (vars, filter, *body), members, false, w),
                Binding::Count => self.counted(t, (vars, filter, *body), members, w),
                Binding::Sum => self.summed(t, (vars, filter, *body), members, w),
                Binding::Each => self.imaged(t, (vars, filter, *body), members, w),
                Binding::Least => self.extremum(t, binder, members, false, w),
                Binding::Greatest => self.extremum(t, binder, members, true, w),
            },
            Binder::ByKeys { gives, keys, .. } => match gives {
                Keyed::Least => self.extremum(t, binder, members, false, w),
                Keyed::Greatest => self.extremum(t, binder, members, true, w),
                Keyed::Each => self.listed_by(t, (vars, filter, keys), members, w),
            },
        })
    }

    /// That `body` holds, where `filter` does, in one of `frames`, each of a
    /// member that the `∃` of `t` lists: the calls that a member names are made
    /// where no member before it holds, as those of a `∨` are.
    fn one_of(
        &mut self,
        t: TermRef<'m>,
        frames: Vec<Framing<'m, W>>,
        (filter, body): (Option<TermRef<'m>>, TermRef<'m>),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = t.ty();
        if self.in_may.is_some() {
            let mut err = None;
            for (head, bound) in frames {
                let res = self.framed(head, bound, |s| match filter {
                    Some(filter) => {
                        let taken = s.meant(filter, w);
                        s.joined(Logic::And, taken, |s, w| s.meant(body, w), ty, w)
                    }
                    None => s.meant(body, w),
                });
                if let Err(why) = res {
                    err.get_or_insert(why);
                }
            }
            if let Some(why) = err {
                return Err(why);
            }
            return Ok(known_of(Value::Truth(true), ty));
        }
        let mut any = Ok(known_of(Value::Truth(false), ty));
        for (head, bound) in frames {
            let member = |s: &mut Self, w: &mut W| {
                s.framed(head, bound, |s| {
                    let Some(filter) = filter else {
                        return s.meant(body, w);
                    };
                    let taken = s.meant(filter, w);
                    s.joined(Logic::And, taken, |s, w| s.meant(body, w), ty, w)
                })
            };
            any = self.joined(Logic::Or, any, member, ty, w);
        }
        any
    }

    /// What a binder ranges over, `over`: members written out, or the
    /// term, the type or the ends it names, read.
    fn members_of(&mut self, over: &Domain<Viewed<'m>>, w: &mut W) -> Result<Members<'m, W>, Why> {
        match over {
            Domain::Collection(held) => {
                if let Form::Op(Operation::Set(set_items)) = held.form() {
                    let mut items = Vec::with_capacity(set_items.len());
                    for item in &set_items {
                        items.push(self.meant(*item, w)?);
                    }
                    let element = self.element_of(held.ty())?;
                    return Ok(Members::Items(items, element, held.ty()));
                }
                let atom = held.place().and_then(|path| {
                    let moment = if held.is_primed_place() {
                        self.moments().1?
                    } else {
                        self.moments().0
                    };
                    self.place_at(&path, moment)
                });
                Ok(Members::Collection(self.meant(*held, w)?, atom))
            }
            Domain::Type(ty) => Ok(Members::OfType(self.resolved(*ty))),
            Domain::Range(range) => {
                let low = self.meant(range.low, w)?;
                let high = self.meant(range.high, w)?;
                self.reads_into([&low, &high]);
                Ok(Members::Range(low, high))
            }
        }
    }

    /// The frame the body of the `∀` or `∃` of `t` is read in for each tuple
    /// of the members it lists, with what each binds: none where it lists
    /// none, or is another binder.
    ///
    /// # Errors
    /// A member has no meaning, or the goal's work runs out.
    pub(super) fn listed_frames(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        w: &mut W,
    ) -> Result<Option<Vec<Framing<'m, W>>>, Why> {
        let (quant, vars, over, _) = binder_common(binder);
        if !matches!(quant, Binding::Every | Binding::Some) {
            return Ok(None);
        }
        let members = match self.members_of(over, w)? {
            Members::Items(items, ..) => items,
            members => match self.known_members(&members, w) {
                Fold::Known((known, ty)) => {
                    let ty = self.resolved(ty);
                    known.into_iter().map(|one| Meant::known(one, ty)).collect()
                }
                Fold::Unfolded => return Ok(None),
                Fold::Refused(why) => return Err(why),
            },
        };
        let mut frames = Vec::new();
        let mut tuples = Tuples::new(members.len(), vars.len(), Vec::new(), 0);
        while let Some((tuple, _)) = tuples.next_tuple(|_, ()| Ok::<_, Why>(None))? {
            if !self.work.take(1) {
                return Err(Why::from(NoValue::Past(fair_value::Bound::Work, t.at())));
            }
            let bind = |(var, nth): (&LocalRef<'m>, &usize)| {
                let member = members.get(*nth)?.clone();
                let member = member.retyped(self.resolved(var.ty()));
                Some((*var, LocalBound::Value(member)))
            };
            let Some(bound) = vars.iter().zip(&tuple).map(bind).collect() else {
                return Ok(None);
            };
            let head = self.head().under(Opens::Member);
            frames.push((head.of_members(tuple.into()), bound));
        }
        Ok(Some(frames))
    }

    /// The type of the members of the set or list type `ty`.
    pub(super) fn element_of(&mut self, ty: TyId) -> Result<TyId, Why> {
        let shape = self.shape(ty)?;
        shape
            .element()
            .ok_or(Why::Fault(CheckerFault::UnexpectedForm))
    }

    /// The members of `members` that the interpreter knows, each a known value, with
    /// the type of a member: the values of a type that evaluation lists,
    /// the members of a known collection, the ints between known
    /// ends that are few, and the known members written out. Refused where
    /// listing fails.
    fn known_members(&mut self, members: &Members<'m, W>, w: &mut W) -> Fold<(Vec<Interim>, TyId)> {
        let domain = match members {
            Members::Items(..) => KnownDomain::SetLiteral,
            Members::Collection(of, _) => KnownDomain::Collection {
                known: of.known_members().is_some(),
            },
            Members::OfType(ty) => KnownDomain::Type(*ty),
            Members::Range(low, high) => KnownDomain::Range(low.ty, low.whole(), high.whole()),
        };
        match expand_domain(domain, self.model.signed()) {
            ExpandDomain::Open => match members {
                Members::OfType(ty) => {
                    let every = self.case.as_ref().and_then(|case| case.every_of(*ty));
                    every.map_or(Fold::Unfolded, |every| {
                        let every = every.into_iter().map(Interim::from);
                        Fold::Known((every.collect(), *ty))
                    })
                }
                Members::Items(..) | Members::Collection(..) | Members::Range(..) => Fold::Unfolded,
            },
            ExpandDomain::Members => match members {
                Members::Items(items, ty, _) => {
                    let Some(values) = all_known(items) else {
                        return Fold::Unfolded;
                    };
                    let known = values.into_iter().cloned().map(Interim::from);
                    Fold::Known((known.collect(), *ty))
                }
                Members::Collection(of, _) => {
                    let Some(values) = of.known_members() else {
                        return Fold::Unfolded;
                    };
                    let values = values
                        .into_iter()
                        .map(|value| Interim::from(value.clone()))
                        .collect();
                    match self.element_of(of.ty) {
                        Ok(ty) => Fold::Known((values, ty)),
                        Err(why) => Fold::Refused(why),
                    }
                }
                Members::OfType(_) | Members::Range(..) => Fold::Unfolded,
            },
            ExpandDomain::Values(ty) => match self.values_of(ty, w) {
                Ok(values) => Fold::Known((values.into_iter().map(Interim::from).collect(), ty)),
                Err(why) => Fold::Refused(why),
            },
            ExpandDomain::Ints(lo, hi) => {
                let Members::Range(low, _) = members else {
                    return Fold::Unfolded;
                };
                let values = (lo..=hi).map(|n| Interim::from(Value::Num(Rational::from(n))));
                Fold::Known((values.collect(), low.ty))
            }
        }
    }

    /// The members a binder of `quant` walks, none where they are not known.
    /// A `∀` or a `∃` walks each member written out, as the domain does, and
    /// any other binder walks the members of the set, each once.
    ///
    /// # Errors
    /// The members of a type or a range have no value to list.
    fn pool(
        &mut self,
        quant: Binding,
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Result<Option<Pool>, Why> {
        let written = match self.known_members(members, w) {
            Fold::Known((known, _)) => known,
            Fold::Unfolded => {
                return Ok(match (members, self.long_ranges) {
                    (Members::Range(low, high), LongRanges::ByInts) => self.known_ints(low, high),
                    _ => None,
                });
            }
            Fold::Refused(why) => return Err(why),
        };
        if !matches!(members, Members::Items(..)) || matches!(quant, Binding::Every | Binding::Some)
        {
            return Ok(Some(Pool::Listed(written)));
        }
        let mut known = Vec::with_capacity(written.len());
        for member in written {
            if !known.contains(&member) {
                known.push(member);
            }
        }
        Ok(Some(Pool::Listed(known)))
    }

    /// The ints from `low` to `high`, however many, where the range is of ints
    /// and both are known.
    fn known_ints(&self, low: &Meant<'m, W>, high: &Meant<'m, W>) -> Option<Pool> {
        if !self.model.signed().holds_ints(low.ty) {
            return None;
        }
        let (Value::Num(low), Value::Num(high)) = (low.whole()?, high.whole()?) else {
            return None;
        };
        Some(Pool::Ints(low.as_int()?, high.as_int()?))
    }

    /// Hands `items` of type `ty` to the domain as known items.
    fn known_ranges(
        &mut self,
        items: Vec<Interim>,
        ty: TyId,
        w: &mut W,
    ) -> Result<(W::Ranges, Handed<'m, W>), Why> {
        let mut values = Vec::with_capacity(items.len());
        let mut known = Vec::with_capacity(items.len());
        for item in items {
            let meant = Meant::known(item, self.resolved(ty));
            let value = self.value(meant.clone(), w)?;
            known.push((value.clone(), meant));
            values.push(value);
        }
        let sort = self.sort_of(ty, w)?;
        let handed = Handed {
            known,
            keeps: Keeps::Calls,
        };
        Ok((w.over_items(values, &sort), handed))
    }

    /// What the domain is handed of `members`: members written out, the
    /// values of a finite type, a range of known ends, or else the
    /// collection, the type or the ends. A known collection is read member
    /// by member where `flat`.
    fn ranging(
        &mut self,
        members: &Members<'m, W>,
        flat: bool,
        at: NodeRef,
        w: &mut W,
    ) -> Result<(W::Ranges, Handed<'m, W>), Why> {
        let unknown = |over: W::Ranges| {
            (
                over,
                Handed {
                    known: Vec::new(),
                    keeps: Keeps::Reads,
                },
            )
        };
        match members {
            Members::Items(items, ty, set) => {
                let mut values = Vec::with_capacity(items.len());
                let mut known = Vec::with_capacity(items.len());
                for item in items {
                    let fitted = self.fitted_to(item.clone(), *ty, w)?;
                    let value = self.value(fitted.clone(), w)?;
                    known.push((value.clone(), fitted));
                    values.push(value);
                }
                // A count is of the members of the set, each once.
                if !flat {
                    let sort = self.sort_of(*set, w)?;
                    let made = w.set(&sort, values);
                    return Ok(unknown(w.over_collection(made, &sort)));
                }
                let sort = self.sort_of(*ty, w)?;
                let handed = Handed {
                    known,
                    keeps: Keeps::Calls,
                };
                Ok((w.over_items(values, &sort), handed))
            }
            Members::Collection(of, _) if !flat => self.over_whole(of, w).map(unknown),
            Members::Collection(..) | Members::OfType(_) | Members::Range(..) => self
                .known_members(members, w)
                .try_map(|(items, ty)| self.known_ranges(items, ty, w))
                .or_ask(|| match members {
                    Members::Collection(of, _) => {
                        if let Some(parts) = of.listed() {
                            let known: Vec<(W::Value, Meant<'m, W>)> = parts
                                .iter()
                                .map(|part| (part.value.clone(), part.meant.clone()))
                                .collect();
                            let handed = Handed {
                                known,
                                keeps: Keeps::Reads,
                            };
                            return self.over_whole(of, w).map(|over| (over, handed));
                        }
                        self.over_whole(of, w).map(unknown)
                    }
                    Members::OfType(ty) => self.over_values(*ty, at, w).map(unknown),
                    Members::Range(low, high) => {
                        let sort = self.sort_of(low.ty, w)?;
                        let count = self.known_ints(low, high).map(|ints| ints.len());
                        let (low, high) =
                            (self.value(low.clone(), w)?, self.value(high.clone(), w)?);
                        Ok(unknown(w.over_range((low, high), count, &sort)))
                    }
                    Members::Items(..) => Err(Why::Fault(CheckerFault::MalformedTerm)),
                }),
        }
    }

    /// The members of the collection `of`, as the domain reads them.
    pub(super) fn over_whole(&mut self, of: &Meant<'m, W>, w: &mut W) -> Result<W::Ranges, Why> {
        let sort = self.sort_of(of.ty, w)?;
        let value = self.value(of.clone(), w)?;
        Ok(w.over_collection(value, &sort))
    }

    /// The values of `ty`, each of which meets the type.
    pub(super) fn over_values(
        &mut self,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Ranges, Why> {
        let sort = self.sort_of(ty, w)?;
        let scope = self.plain_scope(at);
        let unlisted = self.unmeant(Why::from(NoValue::Unread(ty)));
        let mut holds = |w: &mut W, member: &W::Value| self.is_of_type(&scope, member, ty, w);
        Ok(w.over_sort(&sort, unlisted, &mut holds))
    }

    /// That `one`, a value of the sort of `ty`, is a value of `ty`, read in
    /// `scope`: each thing the type says of its values holds of it.
    pub(super) fn is_of_type(
        &mut self,
        scope: &MemberScope<'m, W>,
        one: &W::Value,
        ty: TyId,
        w: &mut W,
    ) -> W::Truth {
        self.in_member_truth(scope, &[], w, |s, w| {
            let meant = Meant::answer(one.clone(), s.resolved(ty), w)?;
            s.says_all(&meant, ty, scope.at, w)?.into_truth(w)
        })
    }

    /// The scope of a body read of the members of `vars`, which `t` binds.
    fn member_scope(&self, t: TermRef<'m>, vars: &[LocalRef<'m>]) -> MemberScope<'m, W> {
        let locals = vars
            .iter()
            .map(|var| (*var, self.resolved(var.ty())))
            .collect();
        MemberScope {
            head: self.head().under(Opens::Member),
            locals,
            at: t.at(),
            known: Vec::new(),
            keeps: Keeps::Reads,
        }
    }

    /// The scope of a body that binds no local, read at `at`.
    pub(super) fn plain_scope(&self, at: NodeRef) -> MemberScope<'m, W> {
        MemberScope {
            head: self.head().under(Opens::Member),
            locals: Vec::new(),
            at,
            known: Vec::new(),
            keeps: Keeps::Reads,
        }
    }

    /// What `with` gives in the scope `scope` of a body, each of its locals
    /// bound to the member of `members` at its place.
    pub(super) fn in_member<T>(
        &mut self,
        scope: &MemberScope<'m, W>,
        members: &[W::Value],
        w: &mut W,
        with: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> Result<T, Why> {
        let bound: BoundLocals<'m, W> = scope
            .locals
            .iter()
            .zip(members)
            .map(|((local, ty), member)| {
                Ok((*local, LocalBound::Value(scope.meant(member, *ty, w)?)))
            })
            .collect::<Result<_, Why>>()?;
        let head = match scope.places(members) {
            Some(places) => scope.head.clone().of_members(places),
            None => scope.head.clone(),
        };
        Ok(self.within((head, bound), scope.keeps, scope.at, w, with))
    }

    /// [`Self::in_member`] for one read of a binder's body, which a domain
    /// makes once per tuple it reads, within the goal's work.
    fn in_member_read<T>(
        &mut self,
        scope: &MemberScope<'m, W>,
        members: &[W::Value],
        w: &mut W,
        with: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> Result<T, Why> {
        if !self.work.take(1) {
            return Err(Why::from(NoValue::Past(fair_value::Bound::Work, scope.at)));
        }
        self.in_member(scope, members, w, with)
    }

    /// Runs `with` in `scope` over `members`, turning any failure into the
    /// domain's failed truth.
    pub(super) fn in_member_truth(
        &mut self,
        scope: &MemberScope<'m, W>,
        members: &[W::Value],
        w: &mut W,
        with: impl FnOnce(&mut Self, &mut W) -> Truthful<'m, W>,
    ) -> W::Truth {
        let holds = self
            .in_member(scope, members, w, with)
            .and_then(|holds| holds);
        self.truth_or_failed(holds, w)
    }

    /// What the body of a binder says of the member bound: its truth,
    /// where the filter takes the member as `every` says.
    fn member_holds(
        &mut self,
        (filter, body): (Option<TermRef<'m>>, TermRef<'m>),
        every: bool,
        w: &mut W,
    ) -> W::Truth {
        let (taken, holds) = self.of_taken(filter, w, |s, w| {
            let holds = s.truth_term(body, w);
            s.truth_or_failed(holds, w)
        });
        Self::vacuously(every, taken, holds, w)
    }

    /// Whether `filter` takes the member bound, and what `read` gives of the member,
    /// which is reached where it does.
    fn of_taken<T>(
        &mut self,
        filter: Option<TermRef<'m>>,
        w: &mut W,
        read: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> (Option<W::Truth>, T) {
        let Some(filter) = filter else {
            return (None, read(self, w));
        };
        let taken = self.truth_term(filter, w);
        let taken = self.truth_or_failed(taken, w);
        let read = self.reached_by(Reach::Opening(taken.clone()), w, read);
        (Some(taken), read)
    }

    /// What a quantifier's body says of one member where a filter reads
    /// it: under `every`, a member the filter rejects holds vacuously;
    /// under `some`, the member is taken and holds.
    fn vacuously(every: bool, filter: Option<W::Truth>, holds: W::Truth, w: &mut W) -> W::Truth {
        match filter {
            None => holds,
            Some(filter) if every => truths::then(filter, &holds, w),
            Some(filter) => truths::both(filter, &holds, w),
        }
    }

    /// `∀` or `∃` over what `members` ranges over.
    fn tested(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, body): (&[LocalRef<'m>], Option<TermRef<'m>>, TermRef<'m>),
        members: &Members<'m, W>,
        every: bool,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (over, known) = self.ranging(members, true, t.at(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let arity = vars.len();
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            let holds = self.in_member_read(&scope, members, w, |s, w| {
                s.member_holds((filter, body), every, w)
            });
            self.truth_or_failed(holds, w)
        };
        let truth = if every {
            w.every(over, arity, &mut each)
        } else {
            w.some(over, arity, &mut each)
        };
        Meant::answer_truth(truth, t.ty(), w)
    }

    /// `count x ∈ c · p`: the count of the members `p` holds of, and over
    /// a list, of the places whose elements it holds of.
    fn counted(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, body): (&[LocalRef<'m>], Option<TermRef<'m>>, TermRef<'m>),
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (over, known) = self.ranging(members, false, t.at(), w)?;
        let sort = self.sort_of(t.ty(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let arity = vars.len();
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            // A member counts where the filter keeps it and the body holds.
            let holds = self.in_member_read(&scope, members, w, |s, w| {
                s.member_holds((filter, body), false, w)
            });
            self.truth_or_failed(holds, w)
        };
        let count = w.count(over, arity, &mut each, &sort);
        Meant::answer(count, t.ty(), w)
    }

    /// `sum x ∈ c · v`: the total of the numbers `v` takes at the members
    /// the filter takes, zero when it takes none.
    fn summed(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, body): (&[LocalRef<'m>], Option<TermRef<'m>>, TermRef<'m>),
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let [_] = vars else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        let flat = !matches!(members, Members::Collection(..));
        let (over, known) = self.ranging(members, flat, t.at(), w)?;
        let sort = self.sort_of(t.ty(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let mut each = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
            self.in_member_read(&scope, std::slice::from_ref(member), w, |s, w| {
                s.image_of((filter, body), w)
            })
            .unwrap_or_else(|why| (None, self.value_or_failed(Err(why), body.ty(), w)))
        };
        let total = w.sum(over, &mut each, &sort);
        Meant::answer(total, t.ty(), w)
    }

    /// `each x ∈ c · v`: the collection of the values `v` takes at the
    /// members the filter takes. Over a list with no filter, it is the
    /// list of the values at each place, and where `v` is `x`, it is `c`.
    fn imaged(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, body): (&[LocalRef<'m>], Option<TermRef<'m>>, TermRef<'m>),
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let [_] = vars else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        if matches!(&*self.shape(t.ty())?, Shape::Map(..)) {
            return self.mapped(t, (vars, filter, body), members, w);
        }
        if let (Members::Collection(of, _), None, Form::Local(own)) = (members, filter, body.form())
            && own == vars[0]
            && of.ty == t.ty()
        {
            return Ok(of.clone());
        }
        let in_places = match members {
            Members::Collection(of, _) => {
                let (result, source) = (self.shape(t.ty())?, self.shape(of.ty)?);
                let lists = (&*result, &*source);
                matches!(lists, (Shape::List(_), Shape::List(_)))
            }
            Members::Items(..) | Members::OfType(_) | Members::Range(..) => false,
        };
        if in_places
            && let Members::Collection(of, _) = members
            && let Some(parts) = of.listed()
            && let Some(result) = self.imaged_listed(t, vars[0], filter, body, parts, w)?
        {
            return Ok(result);
        }
        let (over, known) = self.ranging(members, !in_places, t.at(), w)?;
        let sort = self.sort_of(t.ty(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let mut each = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
            self.in_member_read(&scope, std::slice::from_ref(member), w, |s, w| {
                s.image_of((filter, body), w)
            })
            .unwrap_or_else(|why| (None, self.value_or_failed(Err(why), body.ty(), w)))
        };
        let image = w.image(over, &mut each, &sort);
        Meant::answer(image, t.ty(), w)
    }

    /// `each k ∈ c · (k, v)` where a map is asked: the map whose keys are the members taken
    /// at which `v` is a value, each holding it.
    fn mapped(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, body): (&[LocalRef<'m>], Option<TermRef<'m>>, TermRef<'m>),
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let Shape::Map(key_ty, held_ty) = *self.shape(t.ty())? else {
            return Err(Why::Fault(CheckerFault::UnexpectedForm));
        };
        let sort = self.sort_of(t.ty(), w)?;
        let (over, known) = self.ranging(members, true, t.at(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let mut entry = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
            self.in_member_read(&scope, std::slice::from_ref(member), w, |s, w| {
                let (taken, (is_there, pair)) = s.of_taken(filter, w, |s, w| {
                    let is_there = s.entry_holds(body, w);
                    let pair = s.meant(body, w);
                    (is_there, s.value_or_failed(pair, body.ty(), w))
                });
                (Self::entry_taken(taken, is_there, w), pair)
            })
            .unwrap_or_else(|why| (None, self.value_or_failed(Err(why), body.ty(), w)))
        };
        let made = w.image_unsaid(over.clone(), &mut entry, &sort);
        let (made_keys, keys_sort) = self.map_keys(made.clone(), key_ty, w)?;
        let mut taken = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
            self.in_member_read(&scope, std::slice::from_ref(member), w, |s, w| {
                let (taken, (is_there, key)) = s.of_taken(filter, w, |s, w| {
                    let is_there = s.entry_holds(body, w);
                    let key = s.entry_part(body, 0, w);
                    (is_there, s.value_or_failed(key, key_ty, w))
                });
                (Self::entry_taken(taken, is_there, w), key)
            })
            .unwrap_or_else(|why| (None, self.value_or_failed(Err(why), key_ty, w)))
        };
        let keys = w.image(over.clone(), &mut taken, &keys_sort);
        let same_keys = w.equal(made_keys, keys, &keys_sort);
        let mut each = |w: &mut W, member: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, member, w, |s, w| {
                let (taken, read) = s.of_taken(filter, w, |s, w| {
                    let key = s.entry_part(body, 0, w)?;
                    let key = s.value(key, w)?;
                    let there = s.map_get(made.clone(), key, held_ty, w)?;
                    let there = Meant::answer(there, s.resolved(held_ty), w)?;
                    let held = s.entry_part(body, 1, w)?;
                    let of = held.ty;
                    let held = match s.shape(of)?.held() {
                        Some(_) => s.optional_part(held, of, w)?,
                        None => held,
                    };
                    let holds = s.equal(there, held, t.at(), w)?;
                    Ok::<_, Why>((s.entry_holds(body, w), holds))
                });
                let (is_there, holds) = read?;
                let taken = Self::entry_taken(taken, is_there, w);
                Ok(Self::vacuously(true, taken, holds, w))
            })
        };
        let each = w.every(over, 1, &mut each);
        let holds = truths::both(same_keys, &each, w);
        self.assume(Ok(holds), Given::new(GivenOf::Built, None, self.model), w);
        Meant::answer(made, t.ty(), w)
    }

    /// The key of the pair `entry` is at the member bound, or, at 1, what it holds.
    fn entry_part(&mut self, entry: TermRef<'m>, nth: usize, w: &mut W) -> Meaning<'m, W> {
        let pair = self.meant(entry, w)?;
        self.read_tuple_index(pair, nth, entry.ty(), w)
    }

    /// Whether the member bound is one that `taken` takes and that has an entry, where
    /// `is_there`: none where each is, whatever the member.
    fn entry_taken(
        taken: Option<W::Truth>,
        is_there: Option<W::Truth>,
        w: &mut W,
    ) -> Option<W::Truth> {
        let tests: Vec<W::Truth> = taken.into_iter().chain(is_there).collect();
        (!tests.is_empty()).then(|| truths::all(tests, w))
    }

    /// Whether the pair `entry` holds a value at the member bound: none where it does
    /// whatever the member.
    fn entry_holds(&mut self, entry: TermRef<'m>, w: &mut W) -> Option<W::Truth> {
        let is_there = self.entry_part(entry, 1, w).and_then(|held| {
            let of = held.ty;
            if self.shape(of)?.held().is_none() {
                return Ok(None);
            }
            self.optional_is(held, of, w)?.into_truth(w).map(Some)
        });
        match is_there {
            Ok(is_there) => is_there,
            Err(why) => Some(self.truth_or_failed(Err(why), w)),
        }
    }

    /// Unrolls `each var ∈ listed where filter · body` into a finite list
    /// when `listed` has known elements and every element's filter resolves
    /// to a known bool.
    fn imaged_listed(
        &mut self,
        t: TermRef<'m>,
        var: LocalRef<'m>,
        filter: Option<TermRef<'m>>,
        body: TermRef<'m>,
        parts: &[ReadAt<'m, W>],
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let var_ty = self.resolved(var.ty());
        let head = self.head().under(Opens::Member);
        let mut kept_parts: Vec<&ReadAt<'m, W>> = Vec::with_capacity(parts.len());
        for part in parts {
            if !self.work.take(1) {
                return Err(Why::from(NoValue::Past(fair_value::Bound::Work, t.at())));
            }
            if let Some(cond) = filter {
                let bound = vec![(var, LocalBound::Value(part.meant.clone().retyped(var_ty)))];
                let Ok(checked) =
                    self.within((head.clone(), bound), Keeps::Calls, t.at(), w, |s, w| {
                        s.meant(cond, w)
                    })
                else {
                    return Ok(None);
                };
                match checked.known_truth()? {
                    Some(true) => kept_parts.push(part),
                    Some(false) => {}
                    None => return Ok(None),
                }
            } else {
                kept_parts.push(part);
            }
        }
        let ty = t.ty();
        let element = self.element_of(ty)?;
        let mut meant_out = Vec::with_capacity(kept_parts.len());
        for part in kept_parts {
            let bound = vec![(var, LocalBound::Value(part.meant.clone().retyped(var_ty)))];
            let one = self.within((head.clone(), bound), Keeps::Calls, t.at(), w, |s, w| {
                s.meant(body, w)
            })?;
            meant_out.push(one);
        }
        if let Some(values) = all_known(&meant_out) {
            return Ok(Some(known_of(
                Value::List(values.into_iter().cloned().collect()),
                ty,
            )));
        }
        let mut values = Vec::with_capacity(meant_out.len());
        let mut out_parts = Vec::with_capacity(meant_out.len());
        for one in meant_out {
            let value = self.fit_value(one.clone(), element, w)?;
            let item_meant = match one.held {
                Repr::Known(_) | Repr::Made(..) | Repr::Listed(..) | Repr::Placed(..) => {
                    one.retyped(element)
                }
                Repr::Value(_) | Repr::Truth(_) => Meant::answer(value.clone(), element, w)?,
            };
            out_parts.push(ReadAt {
                value: value.clone(),
                meant: item_meant,
            });
            values.push(value);
        }
        let sort = self.sort_of(ty, w)?;
        Ok(Some(
            Meant::answer(w.list(&sort, values), ty, w)?.listed_of(out_parts),
        ))
    }

    /// Whether the member bound is taken, and the value of `body` of it.
    fn image_of(
        &mut self,
        (filter, body): (Option<TermRef<'m>>, TermRef<'m>),
        w: &mut W,
    ) -> (Option<W::Truth>, W::Value) {
        self.of_taken(filter, w, |s, w| {
            let value = s.meant(body, w);
            s.value_or_failed(value, body.ty(), w)
        })
    }

    /// `min` or `max`: the least or greatest value of the body over the
    /// members the filter takes, or the member first by the keys. Where
    /// the result is optional, it is present exactly where some member is
    /// taken.
    fn extremum(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        members: &Members<'m, W>,
        greatest: bool,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (_, vars, _, filter) = binder_common(binder);
        let [_] = vars else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        let ty = t.ty();
        let held = self.shape(ty)?.held();
        let value_ty = held.unwrap_or(ty);
        let sort = self.sort_of(value_ty, w)?;
        let (over, known) = self.ranging(members, true, t.at(), w)?;
        let taken = over.clone();
        let scope = self.member_scope(t, vars).knowing(known);
        let chosen = match binder {
            Binder::Value { body, .. } => {
                let body = *body;
                let mut each = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
                    self.in_member_read(&scope, std::slice::from_ref(member), w, |s, w| {
                        s.image_of((filter, body), w)
                    })
                    .unwrap_or_else(|why| (None, self.value_or_failed(Err(why), body.ty(), w)))
                };
                w.extreme(over, &mut each, greatest, &sort)
            }
            Binder::ByKeys { keys, .. } => {
                let mut each = |w: &mut W, member: &W::Value| {
                    self.in_member_read(&scope, std::slice::from_ref(member), w, |s, w| {
                        s.keys_of((filter, keys), w)
                    })
                    .unwrap_or_else(|why| (Some(self.truth_or_failed(Err(why), w)), Vec::new()))
                };
                w.first_by(over, &mut each, greatest, &sort)
            }
        };
        if held.is_none() {
            return Meant::answer(chosen, ty, w);
        }
        // An optional result is present exactly where some member is taken.
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, members, w, |s, w| match filter {
                Some(filter) => s.truth_term(filter, w),
                None => Ok(w.truth_of(true)),
            })
        };
        let any = w.some(taken, 1, &mut each);
        let any = Meant::answer_truth(any, self.truth_ty()?, w)?;
        let some = self.case_of(
            any,
            |s, w| {
                let chosen = Meant::answer(chosen, value_ty, w)?;
                s.optional_made(Some(chosen), ty, w)
            },
            w,
        )?;
        let always = Meant::known(Interim::from(Value::Truth(true)), self.truth_ty()?);
        let absent = self.case_of(always, |s, w| s.optional_made(None, ty, w), w)?;
        let mut cases = [some, absent].into_iter();
        self.first_holding(ty, true, |_, _| cases.next().map(Ok), w)
    }

    /// Whether the member bound is taken, and the value of each key of
    /// the order of it.
    fn keys_of(
        &mut self,
        (filter, keys): (Option<TermRef<'m>>, &[(TermRef<'m>, bool)]),
        w: &mut W,
    ) -> KeyedMember<W::Truth, W::Value> {
        self.of_taken(filter, w, |s, w| {
            let mut each = Vec::with_capacity(keys.len());
            for (of, desc) in keys {
                let value = s.meant(*of, w);
                each.push((s.value_or_failed(value, of.ty(), w), *desc));
            }
            each
        })
    }

    /// `each … by keys`: a list of its own that holds the members the filter
    /// takes and no other, each once, where the keys of the element at a place
    /// come before those at each place after it or are the same.
    fn listed_by(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, keys): (&[LocalRef<'m>], Option<TermRef<'m>>, &[(TermRef<'m>, bool)]),
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ([_], Shape::List(element)) = (vars, &*self.shape(t.ty())?) else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        let element = *element;
        let sort = self.sort_of(t.ty(), w)?;
        let made = w.choose(&sort, Vec::new(), false);
        let (over, known) = self.ranging(members, true, t.at(), w)?;
        let scope = self.member_scope(t, vars).knowing(known);
        let member_sort = self.sort_of(element, w)?;
        let set_sort = w.set_sort(&member_sort);
        let mut taken = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
            let taken = filter.map(|filter| {
                self.in_member_truth(&scope, std::slice::from_ref(member), w, |s, w| {
                    s.truth_term(filter, w)
                })
            });
            (taken, member.clone())
        };
        let taken = w.image(over, &mut taken, &set_sort);
        let held = unread(w.set_of(made.clone(), &set_sort), t.ty())?;
        let exact = w.equal(held, taken.clone(), &set_sort);
        let int = w.int_sort();
        let length = unread(w.length(made.clone(), &int), t.ty())?;
        let size = unread(w.length(taken, &int), t.ty())?;
        let single = w.equal(length.clone(), size, &int);
        let [zero, one] = [0, 1].map(|n| w.number(Rational::from(n), &int));
        let last = w.sub(length, one, &int);
        let places = w.over_range((zero, last), None, &int);
        let scope = self.member_scope(t, vars);
        let mut in_turn = |w: &mut W, places: &[W::Value]| -> W::Truth {
            let holds = self.in_turn((&scope, keys), (made.clone(), element), places, w);
            self.truth_or_failed(holds, w)
        };
        let in_turn = w.every(places, 2, &mut in_turn);
        let holds = truths::all(vec![exact, single, in_turn], w);
        self.assume(Ok(holds), Given::new(GivenOf::Built, None, self.model), w);
        Meant::answer(made, t.ty(), w)
    }

    /// That where the first of two `places` of the list `made`, of `element`s,
    /// is before the second, its element's keys are too, or are the same and
    /// the elements are two.
    fn in_turn(
        &mut self,
        (scope, keys): (&MemberScope<'m, W>, &[(TermRef<'m>, bool)]),
        (made, element): (W::Value, TyId),
        places: &[W::Value],
        w: &mut W,
    ) -> Truthful<'m, W> {
        let [first, second] = places else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        let mut read_at = |place: &W::Value, w: &mut W| {
            let member = self.list_element(made.clone(), place.clone(), element, w)?;
            let read = [member.clone()];
            let keys = self.in_member_read(scope, &read, w, |s, w| s.keys_of((None, keys), w).1)?;
            Ok::<_, Why>((member, keys))
        };
        let ((member, one), (later, other)) = (read_at(first, w)?, read_at(second, w)?);
        let member_sort = self.sort_of(element, w)?;
        let again = w.equal(member, later, &member_sort);
        let two = w.not(again);
        let in_turn = self.keys_ahead(one, other, keys, false, w)?;
        let int = w.int_sort();
        let before = w.less(first.clone(), second.clone(), &int);
        let holds = truths::both(two, &in_turn, w);
        Ok(truths::then(before, &holds, w))
    }

    /// That `one`'s key values come before or tie `other`'s by `keys` in turn
    /// (reversed when `greatest`).
    fn keys_ahead(
        &mut self,
        one: Vec<(W::Value, bool)>,
        other: Vec<(W::Value, bool)>,
        keys: &[(TermRef<'m>, bool)],
        greatest: bool,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut ahead = w.truth_of(true);
        for (((mine, desc), (theirs, _)), (key, _)) in one.into_iter().zip(other).zip(keys).rev() {
            let sort = self.sort_of(key.ty(), w)?;
            let same = w.equal(mine.clone(), theirs.clone(), &sort);
            let (before, after) = if desc == greatest {
                (mine, theirs)
            } else {
                (theirs, mine)
            };
            let strictly = w.less(before, after, &sort);
            let tied = truths::both(same, &ahead, w);
            ahead = truths::either(strictly, &tied, w);
        }
        Ok(ahead)
    }

    /// What the binder of `t` computes to, where its members are known
    /// and the filter and the body of each tuple of them are: the value
    /// methods settle it, though a test any tuple settles stands where
    /// another did not compute.
    ///
    /// It is refused where the goal's work runs out, or none settles the
    /// binder and one did not compute, and unfolded where its members are
    /// not known, or a tuple before any that settles it has a read of
    /// neither a known value nor a reason it has none.
    fn folded_binder(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Fold<Value> {
        let layer = self.innermost();
        let calls = (layer.made.len(), layer.named.len());
        match self.known_binder(t, binder, members, w) {
            Ok(Some(value)) => Fold::Known(value),
            Ok(None) => {
                // The domain reads each body again, and names its calls then.
                self.innermost_mut().forget_calls(calls);
                Fold::Unfolded
            }
            Err(why) => Fold::Refused(why),
        }
    }

    /// The value the binder of `t` computes to, as the methods of its
    /// members' values give it: none where a read has neither a known value
    /// nor a reason it has none. It reads one tuple at a time, each within
    /// the goal's work, and stops at the first whose body settles a `∀` or
    /// a `∃`. Of a count, an image or an extreme, it reads past a read with
    /// no value to the last tuple, and ends with that read's reason.
    ///
    /// # Errors
    /// The goal's work runs out before a body that is known, none settles
    /// a `∀` or a `∃` and one did not compute, or a read of a count, an
    /// image or an extreme did not compute: the first such.
    fn known_binder(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Result<Option<Value>, Why> {
        if let (Members::OfType(ty), Some(case)) = (members, self.case.clone())
            && matches!(
                expand_domain(KnownDomain::Type(*ty), self.model.signed()),
                ExpandDomain::Open
            )
            && case.every_of(*ty).is_none()
        {
            let of = OfEvery::of(t, binder, *ty);
            let of = of.ok_or_else(|| Why::from(NoValue::Undecided(t.at())))?;
            let holds = self.of_every(&case, &of, &mut Vec::new(), w)?;
            return Ok(Some(Value::Truth(holds)));
        }
        let (quant, vars, ..) = binder_common(binder);
        let collection_atom = match members {
            Members::Collection(_, atom) => atom.clone(),
            Members::Items(..) | Members::OfType(_) | Members::Range(..) => None,
        };
        let (reads, key_orders): (Vec<TermRef<'m>>, Vec<KeyOrder>) = match binder {
            Binder::Value { body, .. } => (vec![*body], vec![KeyOrder::Ascending]),
            Binder::ByKeys { keys, .. } => {
                keys.iter().map(|&(term, d)| (term, key_order(d))).unzip()
            }
        };
        let Some(known) = self.pool(quant, members, w)? else {
            return Ok(None);
        };
        let ty = reads.first().map_or_else(|| t.ty(), |read| read.ty());
        let truth = |body: Result<Value, NoValue>| {
            body.and_then(|value| {
                let Value::Truth(truth) = value else {
                    return Err(NoValue::Unread(ty));
                };
                Ok(truth)
            })
        };
        // A `∀` or a `∃` joins each body as it is read, and ends where the join settles.
        let (joins, is_every) = match quant {
            Binding::Every => (Some(Logic::And), true),
            Binding::Some => (Some(Logic::Or), false),
            _ => (None, false),
        };
        let mut joined: Result<bool, NoValue> = Ok(is_every);
        let mut kept: Vec<(Option<Value>, Vec<Value>)> = Vec::new();
        // The first read of a count, an image or an extreme with no value,
        // which the binder ends with once the members after it are read, so
        // a read of a model meets each call they read that it gives no value.
        let mut failed: Option<NoValue> = None;
        let (mut tuples, plan) = self.tuples_of(binder, (known, reads), w);
        loop {
            let next = tuples.next_tuple(|at, c| self.holds_of((t, &plan), (at, c), w));
            let Some((tuple, held)) = (match next {
                Ok(next) => next,
                Err(why) => return Err(failed.map_or(why, Why::from)),
            }) else {
                break;
            };
            let within = self.work.take(1 + tuples.owed());
            let (first, said) = self.read_tuple(&plan, (&tuple, held), w);
            let taken = match said {
                Tuple::Unknown => return failed.map_or(Ok(None), |why| Err(Why::from(why))),
                Tuple::Rejected => None,
                Tuple::Taken(each) => Some(each),
            };
            if let (Some(op), Some(body)) = (joins, taken.as_ref().and_then(|each| each.first())) {
                joined = join_truths(&mut (), op, joined, |()| truth(body.clone()));
                if let Ok(to) = joined
                    && op.settled_left(to).is_some()
                {
                    if self.recording && is_every && !to {
                        self.record_binder_witnesses(
                            collection_atom.as_ref(),
                            vars,
                            &tuple,
                            &plan.known,
                        );
                    }
                    return Ok(Some(Value::Truth(to)));
                }
            }
            // The bound is passed only where the body is known.
            if !within {
                let past = NoValue::Past(fair_value::Bound::Work, t.at());
                return Err(Why::from(failed.unwrap_or(past)));
            }
            if let (None, Some(each)) = (joins, taken) {
                match each.into_iter().collect::<Result<_, _>>() {
                    Ok(each) => kept.push((first, each)),
                    Err(why) => {
                        failed.get_or_insert(why);
                    }
                }
            }
        }
        if let Some(why) = failed {
            return Err(Why::from(why));
        }
        if !self.work.take(tuples.owed()) {
            return Err(Why::from(NoValue::Past(fair_value::Bound::Work, t.at())));
        }
        self.of_kept((t, binder), (kept, joined, &key_orders), ty)
    }

    /// Whether `of` holds where its first variables are `bound`: it is read
    /// at each value `case` met, and then at two new ones. Where its terms
    /// only compare a value, one that is none of those they compared it with
    /// gives what each other such value gives. So the two new ones stand for
    /// every value it was not read at, where neither is one a term had at the
    /// other.
    ///
    /// # Errors
    /// No value settles it alone, and the new ones do not stand for the rest.
    fn of_every(
        &mut self,
        case: &super::case::Case<'m>,
        of: &OfEvery<'_, 'm>,
        bound: &mut Vec<(LocalRef<'m>, EvalValue)>,
        w: &mut W,
    ) -> Result<bool, Why> {
        let left = of.vars.get(bound.len()..).unwrap_or_default();
        let Some(var) = left.first() else {
            return self.at_members(of, bound, w);
        };
        let first = case.members(of.ty).unwrap_or_default();
        let mut tried = Tried::default();
        let mut next = first.clone();
        let (mut only_compares, mut tried_new) = (None, false);
        for _ in 0..AGAIN {
            if let Some(said) = self.at_each(case, of, bound, next, &mut tried, w) {
                case.saw(tried.seen);
                return Ok(said);
            }
            next = tried.met(case, of.ty);
            if !next.is_empty() {
                continue;
            }
            let compares = *only_compares.get_or_insert_with(|| self.only_compares(case, of, left));
            let had = tried.at.iter().chain(&tried.seen.values).cloned().collect();
            let Some([one, other]) = case.new_two(of.ty, &had) else {
                break;
            };
            if !tried.failed.is_empty() || tried.seen.unknown || !compares {
                // One new value may settle it alone, and shows what its terms meet.
                if tried_new {
                    break;
                }
                tried_new = true;
                next.push(one);
                continue;
            }
            let (said, mut had) = self.at_one(case, of, bound, (&one, Some(&other)), w);
            let (again, mut had_again) = self.at_one(case, of, bound, (&other, Some(&one)), w);
            let apart = !had.values.contains(&other) && !had_again.values.contains(&one);
            if apart {
                had.values.remove(&one);
                had_again.values.remove(&other);
            }
            tried.seen.join(had);
            tried.seen.join(had_again);
            for (at, said) in [(one, said), (other, again)] {
                match said {
                    Ok(holds) if holds != of.is_every => {
                        case.saw(tried.seen);
                        return Ok(holds);
                    }
                    Ok(_) => {}
                    Err(why) => tried.failed.push((at, why)),
                }
            }
            next = tried.met(case, of.ty);
            if next.is_empty() && apart && !tried.seen.unknown && tried.failed.is_empty() {
                case.saw(tried.seen);
                return Ok(of.is_every);
            }
        }
        // A small value may settle it alone, where a new one is not read as
        // each other is.
        let small = case.small(of.ty);
        if let Some(said) = self.at_each(case, of, bound, small.clone(), &mut tried, w) {
            case.saw(tried.seen);
            return Ok(said);
        }
        let mut had = first.iter().chain(&small);
        let answered = had.all(|one| tried.failed.iter().all(|(at, _)| at != one));
        case.saw(tried.seen);
        if !small.is_empty() && answered && case.small_stand(var.symbol()) {
            return Ok(of.is_every);
        }
        let failed = tried.failed.into_iter().next();
        Err(failed.map_or_else(|| Why::from(NoValue::Undecided(of.t.at())), |(_, why)| why))
    }

    /// What `of` says with its next variable at `one`, and what its terms then
    /// had for values. `beside` is a value no binder in it is to take for a
    /// new one.
    fn at_one(
        &mut self,
        case: &super::case::Case<'m>,
        of: &OfEvery<'_, 'm>,
        bound: &mut Vec<(LocalRef<'m>, EvalValue)>,
        (one, beside): (&EvalValue, Option<&EvalValue>),
        w: &mut W,
    ) -> (Result<bool, Why>, Seen) {
        let Some(var) = of.vars.get(bound.len()) else {
            return (self.at_members(of, bound, w), Seen::default());
        };
        bound.push((*var, one.clone()));
        let found = case.holding(one, beside, || self.of_every(case, of, bound, w));
        bound.pop();
        found
    }

    /// What `of` says where one of `each`, given to its next variable, settles
    /// it alone, of those not `tried` yet.
    fn at_each(
        &mut self,
        case: &super::case::Case<'m>,
        of: &OfEvery<'_, 'm>,
        bound: &mut Vec<(LocalRef<'m>, EvalValue)>,
        each: Vec<EvalValue>,
        tried: &mut Tried,
        w: &mut W,
    ) -> Option<bool> {
        for one in each {
            if tried.at.contains(&one) {
                continue;
            }
            let (said, had) = self.at_one(case, of, bound, (&one, None), w);
            tried.seen.join(had);
            match said {
                Ok(holds) if holds != of.is_every => return Some(holds),
                Ok(_) => {}
                Err(why) => tried.failed.push((one.clone(), why)),
            }
            tried.at.insert(one);
        }
        None
    }

    /// Whether the filter and the body of `of` only compare the value of each
    /// of `vars`.
    fn only_compares(
        &self,
        case: &super::case::Case<'m>,
        of: &OfEvery<'_, 'm>,
        vars: &[LocalRef<'m>],
    ) -> bool {
        let over = |ty: TyId| {
            let is_open = matches!(
                expand_domain(KnownDomain::Type(ty), self.model.signed()),
                ExpandDomain::Open
            );
            if is_open && case.every_of(ty).is_none() {
                ReadOver::Some {
                    asks: case.asks(ty),
                }
            } else {
                ReadOver::Each
            }
        };
        let terms: Vec<_> = of.filter.into_iter().chain([of.body]).collect();
        Compares::only(self.model, of.ty, &over, vars, &terms)
    }

    /// Whether the filter of `of` rules out the values `bound` of its
    /// variables, which then settle nothing, or else its body holds of them.
    fn at_members(
        &mut self,
        of: &OfEvery<'_, 'm>,
        bound: &[(LocalRef<'m>, EvalValue)],
        w: &mut W,
    ) -> Result<bool, Why> {
        if !self.work.take(1) {
            return Err(Why::from(NoValue::Past(fair_value::Bound::Work, of.t.at())));
        }
        let place = self.case.as_ref().map_or(0, super::case::Case::place);
        let locals = bound.iter().map(|(var, value)| {
            let known = Meant::known(Interim::from(value.clone()), self.resolved(var.ty()));
            (*var, LocalBound::Value(known))
        });
        let locals = locals.collect();
        let head = (self.head().under(Opens::Member)).of_members([place].into());
        self.framed(head, locals, |s| {
            let mut truth = |term: TermRef<'m>| -> Result<bool, Why> {
                let said = s.meant(term, w)?.known_truth()?;
                said.ok_or_else(|| Why::from(NoValue::Undecided(term.at())))
            };
            if let Some(filter) = of.filter
                && !truth(filter)?
            {
                return Ok(of.is_every);
            }
            truth(of.body)
        })
    }

    /// Notes for the case what `binder` reads inside of what it `kept` of each
    /// member.
    ///
    /// # Errors
    /// A read has no value.
    fn reads_kept(
        &self,
        binder: &Binder<Viewed<'m>>,
        kept: &[(Option<Value>, Vec<Value>)],
    ) -> Result<(), NoValue> {
        let inside = match binder {
            Binder::Value { quant, .. } => match quant {
                Binding::Every | Binding::Some | Binding::Count | Binding::Each => false,
                Binding::Sum | Binding::Least | Binding::Greatest => true,
            },
            Binder::ByKeys { .. } => true,
        };
        if let Some(case) = self.case.as_ref().filter(|_| inside) {
            for one in kept.iter().flat_map(|(_, each)| each) {
                case.read_into([&one.clone().leave()?]);
            }
        }
        Ok(())
    }

    /// The value the binder `binder` of `t` computes to from what it `kept`
    /// of each member read and what a `∀` or a `∃` `joined`, whose bodies
    /// read values of `ty`, and the order of its keys.
    fn of_kept(
        &mut self,
        (t, binder): (TermRef<'m>, &Binder<Viewed<'m>>),
        (kept, joined, key_orders): KeptReads<'_>,
        ty: TyId,
    ) -> Result<Option<Value>, Why> {
        let (quant, ..) = binder_common(binder);
        self.reads_kept(binder, &kept)?;
        if let Binder::ByKeys {
            gives: Keyed::Each, ..
        } = binder
        {
            return Ok(keyed_members(kept).map(|members| in_order(members, key_orders)));
        }
        let truth = |body: Value| match body {
            Value::Truth(truth) => Ok(truth),
            _ => Err(NoValue::Unread(ty)),
        };
        let bodies = |kept: Vec<(Option<Value>, Vec<Value>)>| -> Vec<Value> {
            kept.into_iter()
                .filter_map(|(_, each)| each.into_iter().next())
                .collect()
        };
        let truths = |bodies: Vec<Value>| -> Vec<Result<bool, NoValue>> {
            bodies.into_iter().map(truth).collect()
        };
        Ok(Some(match quant {
            Binding::Every | Binding::Some => Value::Truth(joined?),
            Binding::Count => counted(truths(bodies(kept)))?,
            Binding::Sum => summed(bodies(kept), t.at())?,
            Binding::Each => match &*self.shape(t.ty())? {
                Shape::List(_) => Value::List(bodies(kept).into()),
                Shape::Set(_) => imaged(bodies(kept)),
                Shape::Map(..) => mapped(bodies(kept), t.at())?,
                _ => return Ok(None),
            },
            Binding::Least | Binding::Greatest => {
                if kept.is_empty() && self.shape(t.ty())?.held().is_none() {
                    return Ok(None);
                }
                return Ok(known_extremum(
                    binder,
                    kept,
                    key_orders,
                    extreme_order(quant.is_greatest()),
                ));
            }
        }))
    }

    fn record_binder_witnesses(
        &mut self,
        collection_atom: Option<&Atom>,
        vars: &[LocalRef<'m>],
        tuple: &[usize],
        known: &Pool,
    ) {
        for (var, nth) in vars.iter().zip(tuple) {
            if let Some(item) = known.get(*nth)
                && let Ok(val) = item.into_whole().and_then(Value::leave)
            {
                self.witnesses
                    .push((collection_atom.cloned(), var.symbol(), val));
            }
        }
    }

    /// Each variable of `plan` bound to its known member at its place among
    /// `places`: none where a place has no member.
    fn bound_at(&self, plan: &Plan<'_, 'm>, places: &[usize]) -> Option<BoundLocals<'m, W>> {
        let bind = |(var, nth): (&LocalRef<'m>, &usize)| {
            let member = Meant::known(plan.known.get(*nth)?, self.resolved(var.ty()));
            Some((*var, LocalBound::Value(member)))
        };
        plan.vars.iter().zip(places).map(bind).collect()
    }

    /// The truth of `conjunct` of the known members of `plan` at `places`,
    /// read within the goal's work: none where it is not known.
    ///
    /// # Errors
    /// The goal's work runs out, which the binder of `t` says.
    fn holds_of(
        &mut self,
        (t, plan): (TermRef<'m>, &Plan<'_, 'm>),
        (places, conjunct): (&[usize], TermRef<'m>),
        w: &mut W,
    ) -> Result<Option<bool>, Why> {
        if !self.work.take(1) {
            return Err(Why::from(NoValue::Past(fair_value::Bound::Work, t.at())));
        }
        let Some(bound) = self.bound_at(plan, places) else {
            return Ok(None);
        };
        let head = self.head().under(Opens::Member);
        let head = head.of_members(places.into());
        let said = self.framed(head, bound, |s| s.meant(conjunct, w));
        Ok(said.ok().and_then(|said| said.known_truth().ok().flatten()))
    }

    /// What `plan` reads of the tuple of its known members at the places
    /// `tuple`, where `all_held` says whether each conjunct its walk read
    /// of the tuple held, with the value of its first member: no known
    /// value where a place has no member.
    fn read_tuple(
        &mut self,
        plan: &Plan<'_, 'm>,
        (tuple, all_held): (&[usize], bool),
        w: &mut W,
    ) -> (Option<Value>, Tuple) {
        let first = tuple.first().and_then(|nth| plan.known.get(*nth));
        let first = first.and_then(|member| member.into_whole().ok());
        let Some(bound) = self.bound_at(plan, tuple) else {
            return (first, Tuple::Unknown);
        };
        let (filter, reads) = plan.reads(all_held);
        let head = self.head().under(Opens::Member);
        let head = head.of_members(tuple.into());
        let said = self.framed(head, bound, |s| s.tuple_read((filter, &reads), w));
        (first, said)
    }

    /// The tuples of `binder` over the `known` members that it reads, and
    /// the plan of what it `reads` of each. Each conjunct of the read that
    /// narrows them, as [`Narrows`] names it, narrows the variable of the
    /// last place it reads, where each other local it reads stands around
    /// the binder: an equality `v.f = e` or `a.x = b.y` through a field
    /// index, and else, where a variable comes after it, read of each
    /// member of it once for each tuple of the members before it. A
    /// conjunct is read so only where each conjunct written before it is
    /// picked or read so at no later place, so the walk reads no conjunct
    /// a read of the whole would not.
    fn tuples_of<'a>(
        &mut self,
        binder: &'a Binder<Viewed<'m>>,
        (known, reads): (Pool, Vec<TermRef<'m>>),
        w: &mut W,
    ) -> (Tuples<TermRef<'m>>, Plan<'a, 'm>) {
        let (_, vars, _, filter) = binder_common(binder);
        let narrows = Narrows::of(binder);
        let mut walk = Vec::new();
        let mut left = Vec::new();
        let mut owed = 0;
        let mut members = None;
        // The last place narrowed, while each conjunct so far was picked or read.
        let mut reading = Some(0);
        for conjunct in narrows.map_or_else(Vec::new, Narrows::conjuncts) {
            let Some(place) = self.place_read(conjunct, vars) else {
                left.push(conjunct);
                reading = None;
                continue;
            };
            let known = (&known, &mut members);
            if let Some((picked, picks_owed)) = self.picked(conjunct, (vars, place), known, w) {
                owed += picks_owed;
                walk.push((place, picked));
                left.push(conjunct);
                reading = reading.map(|last| last.max(place));
            } else if place + 1 < vars.len() && reading.is_some_and(|last| last <= place) {
                walk.push((place, Narrow::Read(conjunct)));
                reading = Some(place);
            } else {
                left.push(conjunct);
                reading = None;
            }
        }
        let reads_any = (walk.iter()).any(|(_, narrow)| matches!(narrow, Narrow::Read(_)));
        let tuples = Tuples::new(known.len(), vars.len(), walk, owed);
        let plan = Plan {
            vars,
            known,
            filter,
            reads,
            narrows: narrows.filter(|_| reads_any),
            left,
        };
        (tuples, plan)
    }

    /// The place among `vars` of the last variable `t` reads, 0 where it
    /// reads none: none where another local it reads does not stand around
    /// the binder, or it binds a local for the terms beside it.
    fn place_read(&self, t: TermRef<'m>, vars: &[LocalRef<'m>]) -> Option<usize> {
        let mut last = 0;
        for local in t.reads_locals()? {
            match vars.iter().position(|var| *var == local) {
                Some(place) => last = last.max(place),
                None if self.stands(local).is_ok() => {}
                None => return None,
            }
        }
        Some(last)
    }

    /// The narrow of the variable at `place` among `vars` through a field
    /// index of the `known` members, where `conjunct` is `v.f = e`, of the
    /// variable `v` at `place` and an `e` that reads no variable, or
    /// `a.x = b.y` of a variable `a` before `b` at `place`, with the reads
    /// its picks owe. `members` holds the members, known whole, once read.
    fn picked(
        &mut self,
        conjunct: TermRef<'m>,
        (vars, place): (&[LocalRef<'m>], usize),
        (known, members): (&Pool, &mut Option<WholeMembers>),
        w: &mut W,
    ) -> Option<(Narrow<TermRef<'m>>, usize)> {
        // An int has no field to pick it by.
        let Pool::Listed(known) = known else {
            return None;
        };
        let Form::Op(Operation::Equal(Common::At(_), _, [left, right])) = conjunct.form() else {
            return None;
        };
        for (side, other) in [(left, right), (right, left)] {
            let Some((at, field, of)) = field_of_var(side, vars).filter(|(at, ..)| *at == place)
            else {
                continue;
            };
            let by = match field_of_var(other, vars) {
                Some((by_at, by_field, by_of)) if by_at < at => Some((by_at, by_field, by_of)),
                Some(_) => continue,
                // `e` is read once, around the binder.
                None if (other.reads_locals())
                    .is_none_or(|reads| reads.iter().any(|local| vars.contains(local))) =>
                {
                    continue;
                }
                None => None,
            };
            // A side of no sort fails the equality rather than making it false.
            let mut terms = [conjunct, side, of, other]
                .into_iter()
                .chain(by.map(|by| by.2));
            if terms.any(|term| self.sort_of(term.ty(), w).is_err()) {
                continue;
            }
            let members = members.get_or_insert_with(|| {
                known.iter().map(|member| member.whole().cloned()).collect()
            });
            let members = members.clone()?;
            let mut owed = 0;
            let by = if let Some((by_at, by_field, by_of)) = by {
                let picks = self.picks_of(&members, (vars[by_at], by_of), by_field, w);
                owed += self.work.owed(&picks);
                By::Place(by_at, picks)
            } else {
                let Some(value) = self.plain_value(other, w) else {
                    continue;
                };
                By::Value(value)
            };
            let picks = self.picks_of(&members, (vars[at], of), field, w);
            owed += self.work.owed(&picks);
            return Some((Narrow::Picked { picks, by }, owed));
        }
        None
    }

    /// The value of `t`, read as a member's body reads it, where it is
    /// known whole and holds no template with a hole.
    fn plain_value(&mut self, t: TermRef<'m>, w: &mut W) -> Option<EvalValue> {
        let head = self.head().under(Opens::Member);
        let meant = self.framed(head, Vec::new(), |s| s.meant(t, w)).ok()?;
        meant.whole()?.clone().leave().ok()
    }

    /// The picks of `field` over `members`, each read as the binder's
    /// variable `var` is and its field read at the type of `of`, as the
    /// binder's own read `var.field` reads it. A member is known whole, so its
    /// field is read in no frame and for no work, and every goal makes the
    /// same picks. Whichever goal made them, the case notes that the field is
    /// read.
    fn picks_of(
        &mut self,
        members: &Arc<[Value]>,
        (var, of): (LocalRef<'m>, TermRef<'m>),
        field: FieldId,
        w: &mut W,
    ) -> Arc<Picks> {
        let of = PicksOf {
            members: Arc::clone(members),
            member: self.resolved(var.ty()),
            holder: self.resolved(of.ty()),
            field,
        };
        if let Some(case) = self.case.as_ref().filter(|_| !members.is_empty()) {
            case.read_field(field);
        }
        let within = self.within;
        within.picks(of, |of| {
            let values = (of.members.iter())
                .map(|member| {
                    let member = Meant::known(Interim::from(member.clone()), of.member);
                    let member = self.read_at(member, of.holder).ok()?;
                    let read = self.carried_field(member, of.field, of.holder, w).ok()?;
                    read.whole()?.clone().leave().ok()
                })
                .collect();
            Picks::of(values)
        })
    }

    /// What the reads `reads` of a binder give of the tuple bound, where
    /// the filter takes it and each is a known value or has none: a
    /// filter with no value fails each read.
    fn tuple_read(
        &mut self,
        (filter, reads): (Option<Read<'m, '_>>, &[Read<'m, '_>]),
        w: &mut W,
    ) -> Tuple {
        if let Some(filter) = filter {
            let taken = self
                .read_of(filter, w)
                .and_then(|said| said.known_truth())
                .map_err(Why::no_value);
            match taken {
                Ok(Some(true)) => {}
                Ok(Some(false)) => return Tuple::Rejected,
                Ok(None) => return Tuple::Unknown,
                Err(failed) => {
                    return Tuple::Taken(reads.iter().map(|_| Err(failed.clone())).collect());
                }
            }
        }
        let mut each = Vec::with_capacity(reads.len());
        for read in reads {
            match self.read_of(*read, w) {
                Err(why) => each.push(Err(why.no_value())),
                Ok(said) => match said.whole() {
                    Some(value) => each.push(Ok(value.clone())),
                    None => return Tuple::Unknown,
                },
            }
        }
        Tuple::Taken(each)
    }

    /// What `read` means of the tuple bound: a term's meaning, and a
    /// conjunction left joined as `∧` joins it.
    fn read_of(&mut self, read: Read<'m, '_>, w: &mut W) -> Meaning<'m, W> {
        let all = |s: &mut Self, left: &[TermRef<'m>], w: &mut W| -> Meaning<'m, W> {
            let ty = s.truth_ty()?;
            let Some((first, rest)) = left.split_first() else {
                return Ok(known_of(Value::Truth(true), ty));
            };
            let mut all = s.meant(*first, w);
            for conjunct in rest {
                all = s.joined(Logic::And, all, |s, w| s.meant(*conjunct, w), ty, w);
            }
            all
        };
        match read {
            Read::Term(t) => self.meant(t, w),
            Read::All(left) => all(self, left, w),
            Read::Then(left, then) => {
                let premise = all(self, left, w);
                let ty = self.truth_ty()?;
                self.joined(Logic::Implies, premise, |s, w| s.meant(then, w), ty, w)
            }
        }
    }

    /// `x ∈ S` of the term `t` (`∉` is lowered to `¬(x ∈ S)`).
    pub(super) fn in_test(
        &mut self,
        t: TermRef<'m>,
        elem: TermRef<'m>,
        of: &MemberIn<Viewed<'m>>,
        common: &Common,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(done) = self.note_outcome(t, w) {
            return done;
        }
        let at = t.at();
        let holds = match of {
            MemberIn::Collection(held, _) => {
                let value = self.meant(elem, w)?;
                let held = self.meant(*held, w)?;
                self.in_collection(value, held, common, at, w)?
            }
            MemberIn::Range(range) => {
                let value = self.meant(elem, w)?;
                let low = self.meant(range.low, w)?;
                let high = self.meant(range.high, w)?;
                let above = self.number_order(false, low, value.clone(), w)?;
                let below = self.number_order(false, value, high, w)?;
                truths::all(vec![above, below], w)
            }
            MemberIn::Type(ty, _) => {
                let value = self.meant(elem, w)?;
                let value = self.read_at(value, elem.ty())?;
                self.in_type(&value, *ty, at, w)?.into_truth(w)?
            }
        };
        Meant::answer_truth(holds, t.ty(), w)
    }

    /// A choice by cases of the term `t`: the value of the first case
    /// whose test takes the subjects, and no test need take them. Where
    /// each test up to the first that holds is known, it is that case's
    /// value, and no case holds where each is known not to. Where there
    /// are no arms, the domain chooses, as in [`Self::first_holding`].
    pub(super) fn matched(
        &mut self,
        t: TermRef<'m>,
        subject_terms: &[TermRef<'m>],
        arms: &[Arm<Viewed<'m>>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(t.ty());
        self.matched_with(
            subject_terms,
            arms,
            ty,
            |s, body, w| {
                let value = s.meant(body, w)?;
                s.fitted_to(value, ty, w)
            },
            w,
        )
    }

    pub(super) fn matched_with(
        &mut self,
        subject_terms: &[TermRef<'m>],
        arms: &[Arm<Viewed<'m>>],
        ty: TyId,
        mut eval_body: impl FnMut(&mut Self, TermRef<'m>, &mut W) -> Meaning<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let mut subjects = Vec::with_capacity(subject_terms.len());
        let mut evaluated = Vec::new();
        for subject in subject_terms {
            let meant = self.meant(*subject, w)?;
            if w.tracks_value_cost() {
                evaluated.push(self.value(meant.clone(), w)?);
                subjects.push((*subject, meant.bound_in(w)));
            } else {
                subjects.push((*subject, meant));
            }
        }
        let mut arms = arms.iter();
        let next = |s: &mut Self, w: &mut W| {
            let arm = arms.next()?;
            Some(s.scoped([], |s| s.case_of_arm(&subjects, arm, &mut eval_body, w)))
        };
        let result = self.first_holding(ty, false, next, w)?;
        if !w.tracks_value_cost() || evaluated.is_empty() {
            return Ok(result);
        }
        let result_ty = result.ty;
        match result.held {
            Repr::Value(value) => Meant::answer(w.after(&evaluated, value), result_ty, w),
            Repr::Made(value, made) => Ok(Meant {
                held: Repr::Made(w.after(&evaluated, value), made),
                ..result
            }),
            Repr::Listed(value, parts) => Ok(Meant {
                held: Repr::Listed(w.after(&evaluated, value), parts),
                ..result
            }),
            Repr::Placed(value, was) => Ok(Meant {
                held: Repr::Placed(w.after(&evaluated, value), was),
                ..result
            }),
            Repr::Truth(truth) => {
                Meant::answer_truth(w.after_truth(&evaluated, truth), result_ty, w)
            }
            Repr::Known(_) => {
                let value = self.value(result, w)?;
                Meant::answer(w.after(&evaluated, value), result_ty, w)
            }
        }
    }

    /// One case of a `match`: the test that takes it, and its value.
    fn case_of_arm(
        &mut self,
        subjects: &[(TermRef<'m>, Meant<'m, W>)],
        arm: &Arm<Viewed<'m>>,
        eval_body: &mut impl FnMut(&mut Self, TermRef<'m>, &mut W) -> Meaning<'m, W>,
        w: &mut W,
    ) -> Result<Case<'m, W>, Why> {
        let truth_ty = self.truth_ty()?;
        let mut test = Meant::known(Interim::from(Value::Truth(true)), truth_ty);
        for ((subject, value), pat) in subjects.iter().zip(&arm.pats) {
            let on = Against::of(*subject);
            let value = value.clone();
            test = self.joined(
                Logic::And,
                Ok(test),
                |s, w| s.tried(|s, binds| s.takes(on, value, *pat, binds, w)),
                truth_ty,
                w,
            )?;
        }
        if let Some(when) = arm.when {
            test = self.joined(Logic::And, Ok(test), |s, w| s.meant(when, w), truth_ty, w)?;
        }
        self.case_of(test, |s, w| eval_body(s, arm.value, w), w)
    }

    /// A value read as a value of another type, the term `t`.
    pub(super) fn coerce(
        &mut self,
        t: TermRef<'m>,
        how: &Coercion,
        of: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let value = self.meant(of, w)?;
        self.coerced(how, value, (of.ty(), t.ty()), t.at(), w)
    }

    /// `named`, the name of a record's declared value of the type `from`,
    /// read at `to` as that value: the value it declares as `to` reads it,
    /// or the one value of `to` the name stands for.
    fn name_read(
        &mut self,
        named: Meant<'m, W>,
        (from, to): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let sym = match named.whole() {
            Some(Value::Node(holder)) => Sym::of_holder(*holder),
            _ => None,
        };
        if let Some(Ok(declared)) = sym.map(|sym| self.declared_at(sym, at, w)) {
            return self.read_into(declared, to, at, w);
        }
        let read = self.func(CallingOf::Reflect, &[from], to, w)?;
        let node = self.value(named, w)?;
        let call = CallAt::new(Calling::new(CallingOf::Reflect, self.model), at);
        Meant::answer(w.apply(&read, call, &[node]), to, w)
    }

    /// `value`, of the type `from`, read as `how` says at the type `to`.
    fn coerced(
        &mut self,
        how: &Coercion,
        value: Meant<'m, W>,
        (from, to): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (from, to) = (self.resolved(from), self.resolved(to));
        if self.one_sort(from, to)? {
            return Ok(value.retyped(to));
        }
        let ambiguous_num_sum = self.is_sum(to)
            && matches!(value.whole(), Some(Value::Num(_)))
            && self
                .model
                .signed()
                .types()
                .numbers_never(to, from)
                .is_none();
        if value.whole().is_some() && !how.changes_value() && !ambiguous_num_sum {
            return Ok(value.retyped(to));
        }
        let (declared, origin) = (value.declared, value.origin.clone());
        let preserve = !how.changes_value();
        let made = match how {
            Coercion::Same(_) => self.read_at(value, to),
            Coercion::IntToRatio(_) => self.fitted_to(value, to, w),
            Coercion::Provides(by) => self.provided_value(value, by, (from, to), w),
            Coercion::Absent(_) => self.optional_made(None, to, w),
            Coercion::Wrap(coercion::Wrapped(wrap, then)) => {
                self.wrapped(wrap, then, value, (from, to), at, w)
            }
            Coercion::Arms(coercion::ByArm(each)) => {
                self.coerced_by_arm(each, &value, (from, to), at, w)
            }
            Coercion::Upcast(_) | Coercion::Args(_) => {
                // A type that holds itself would be made again without end.
                if self.widening.contains(&(from, to)) {
                    return Err(Why::from(NoValue::Unread(from)));
                }
                self.widening.push((from, to));
                let made = self.widened(&value, (from, to), at, w);
                self.widening.pop();
                made
            }
            Coercion::Element(coercion::Element(how)) => {
                let of = (self.element_of(from)?, self.element_of(to)?);
                let one = |s: &mut Self, one, w: &mut W| s.coerced(how, one, of, at, w);
                self.elements_read(&value.retyped(from), to, at, one, w)
            }
            Coercion::Pair(coercion::Pair(key, held)) => {
                let (source, target) = (self.shape(from)?, self.shape(to)?);
                let (Shape::Map(from_key, from_held), Shape::Map(to_key, to_held)) =
                    (&*source, &*target)
                else {
                    return Err(Why::Fault(CheckerFault::UnexpectedForm));
                };
                let (keys, helds) = ((*from_key, *to_key), (*from_held, *to_held));
                let key = |s: &mut Self, one, w: &mut W| s.coerced(key, one, keys, at, w);
                let held = |s: &mut Self, one, w: &mut W| s.coerced(held, one, helds, at, w);
                self.pairs_read(value.retyped(from), to, at, (key, held), w)
            }
            Coercion::Tuple(coercion::Tuple(steps)) => {
                self.coerced_tuple(steps, &value, (from, to), at, w)
            }
            Coercion::Named(_) => self.name_read(value, (from, to), at, w),
            Coercion::Variant(_) => self.coerced_variant(value, (from, to), w),
        };
        if !preserve {
            return made;
        }
        made.map(|mut out| {
            if out.declared.is_none() {
                out.declared = declared;
            }
            if out.origin.is_none() {
                out.origin = origin;
            }
            out
        })
    }

    /// `value`, a record or an enum's value of the type `from`, made again
    /// at `to` of its fields, each fitted to the type `to` holds it at.
    fn widened(
        &mut self,
        value: &Meant<'m, W>,
        (from, to): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let shape = self.shape(to)?;
        let Shape::Data {
            of: FamilyOf::Enum(_),
            arms,
            ..
        } = &*shape
        else {
            let mut fields = Vec::new();
            for field in self.fields_of(to)? {
                let read = self.read_field(value.clone(), field, from, w)?;
                let held_at = self.field_ty(field, to)?;
                fields.push((field, self.read_into(read, held_at, at, w)?));
            }
            return self.record_made(to, fields, w);
        };
        let mut arms = arms.iter();
        let next = |s: &mut Self, w: &mut W| {
            let (variant, parts) = arms.find_map(|(arm, parts)| match arm {
                ArmOf::Variant(variant) => Some((*variant, parts)),
                _ => None,
            })?;
            let is = s.is_variant(value.clone(), variant, from, w);
            Some(is.and_then(|is| {
                s.case_of(
                    is,
                    |s, w| {
                        let mut fields = Vec::new();
                        for (part, held_at) in parts {
                            let PartOf::Field(field) = *part else {
                                return Err(Why::Fault(CheckerFault::UnexpectedForm));
                            };
                            let of = (variant, field);
                            let read = s.read_variant_field(value.clone(), from, of, w)?;
                            fields.push((field, s.read_into(read, *held_at, at, w)?));
                        }
                        s.variant_made(variant, to, fields, w)
                    },
                    w,
                )
            }))
        };
        self.first_holding(to, true, next, w)
    }

    /// `value` fitted to the type `to`, as the types let its own be read.
    pub(super) fn read_into(
        &mut self,
        value: Meant<'m, W>,
        to: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (from, to) = (self.resolved(value.ty), self.resolved(to));
        match self.model.signed().read_as(from, to) {
            Some(how) => self.coerced(&how, value, (from, to), at, w),
            None => self.fitted_to(value, to, w),
        }
    }

    /// `value` read through the wrap `wrap`, then as `then` says.
    fn wrapped(
        &mut self,
        wrap: &Wrap,
        then: &Coercion,
        value: Meant<'m, W>,
        (from, to): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        match wrap {
            Wrap::Retype(_) => self.coerced(then, value, (from, to), at, w),
            Wrap::Lift => {
                let inner = self.shape(to)?.held().unwrap_or(to);
                let value = self.coerced(then, value, (from, inner), at, w)?;
                self.optional_made(Some(value), to, w)
            }
            Wrap::Present => {
                let (source, target) = (self.shape(from)?.held(), self.shape(to)?.held());
                let (Some(inner_from), Some(inner_to)) = (source, target) else {
                    return self.coerced(then, value, (from, to), at, w);
                };
                let present = self.optional_is(value.clone(), from, w)?;
                let some = self.case_of(
                    present,
                    |s, w| {
                        let held = s.optional_part(value, from, w)?;
                        let held = s.coerced(then, held, (inner_from, inner_to), at, w)?;
                        s.optional_made(Some(held), to, w)
                    },
                    w,
                )?;
                let always = Meant::known(Interim::from(Value::Truth(true)), self.truth_ty()?);
                let none = self.case_of(always, |s, w| s.optional_made(None, to, w), w)?;
                let mut cases = [some, none].into_iter();
                self.first_holding(to, true, |_, _| cases.next().map(Ok), w)
            }
            Wrap::Inject(arm) => {
                let raw_arm = *arm;
                let arm = self.resolved(raw_arm);
                let value = self.coerced(then, value, (from, arm), at, w)?;
                let shape = self.shape(to)?;
                let Some(arms) = shape.arms().map(<[TyId]>::to_vec) else {
                    return Ok(value);
                };
                // Where the arm asks more of the value, another may be the one that has it.
                let known = arms
                    .iter()
                    .position(|one| *one == raw_arm || self.resolved(*one) == arm)
                    .filter(|_| !then.owes());
                self.at_first_arm(&value, (to, &arms), known, at, w)
            }
        }
    }

    /// A value of the sum `from`, read by each arm as `each` says, at `to`.
    fn coerced_by_arm(
        &mut self,
        each: &[(TyId, Coercion)],
        value: &Meant<'m, W>,
        (from, to): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let resolved: Vec<(TyId, Vec<TyId>, &Coercion)> = each
            .iter()
            .map(|(arm, how)| {
                let ty = self.resolved(*arm);
                let arms = (self.model.signed().types().ty(ty).arms_of().into_iter())
                    .map(fair_types::kind::Ty::id)
                    .collect();
                (ty, arms, how)
            })
            .collect();
        let is_another = each.iter().any(|(_, how)| how.changes_value());
        let preserve = |read: Meant<'m, W>| match value.placed() {
            Some(was) if !is_another => read.placed_from(was.clone()),
            _ => read,
        };
        if !self.is_sum(from) {
            for &(ty, ref sub, how) in &resolved {
                if ty == from {
                    return self
                        .coerced(how, value.clone(), (from, to), at, w)
                        .map(preserve);
                }
                if sub.contains(&from) {
                    return self.read_into(value.clone(), to, at, w).map(preserve);
                }
            }
            return self.first_holding(to, false, |_, _| None, w).map(preserve);
        }
        let arms = self.sum_arms(from)?;
        let mut cases = Vec::with_capacity(arms.len());
        for (nth, &target) in arms.iter().enumerate() {
            let matched = resolved.iter().find_map(|&(ty, ref sub, how)| {
                if ty == target {
                    Some((how, true))
                } else if sub.contains(&target) {
                    Some((how, false))
                } else {
                    None
                }
            });
            let Some((how, exact)) = matched else {
                continue;
            };
            let is = self.sum_is(value.clone(), from, nth, w)?;
            let case = self.case_of(
                is,
                |s, w| {
                    let there = s.sum_part(value.clone(), from, nth, w)?;
                    if exact {
                        s.coerced(how, there, (target, to), at, w)
                    } else {
                        s.read_into(there, to, at, w)
                    }
                },
                w,
            )?;
            cases.push(case);
        }
        let covers = cases.len() == arms.len();
        let mut cases = cases.into_iter();
        let read = self.first_holding(to, covers, |_, _| cases.next().map(Ok), w)?;
        Ok(preserve(read))
    }

    /// The collection of `to` of each element of `value` as `one` reads it.
    pub(super) fn elements_read(
        &mut self,
        value: &Meant<'m, W>,
        to: TyId,
        at: NodeRef,
        mut one: impl FnMut(&mut Self, Meant<'m, W>, &mut W) -> Meaning<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (from_el, to_el) = (self.element_of(value.ty)?, self.element_of(to)?);
        let mut fold = Fold::Unfolded;
        let known = value.known_members().zip(value.whole());
        if let Some((items, whole)) = known {
            let mut each = Vec::with_capacity(items.len());
            let mut all_read = true;
            for item in items {
                let item = Meant::known(Interim::from(item.clone()), self.resolved(from_el));
                let read = one(self, item, w)?;
                let Some(read) = read.whole() else {
                    all_read = false;
                    break;
                };
                each.push(read.clone());
            }
            if all_read && let Some(made) = whole.with_members(each) {
                fold = Fold::Known(known_of(made, to));
            }
        }
        fold.or_ask(|| {
            let over = self.over_whole(value, w)?;
            let scope = self.plain_scope(at);
            let sort = self.sort_of(to, w)?;
            let mut each = |w: &mut W, member: &W::Value| -> (Option<W::Truth>, W::Value) {
                self.in_member(&scope, &[], w, |s, w| {
                    let read = Meant::answer(member.clone(), s.resolved(from_el), w)
                        .and_then(|member| one(s, member, w));
                    (None, s.value_or_failed(read, to_el, w))
                })
                .unwrap_or_else(|why| (None, self.value_or_failed(Err(why), to_el, w)))
            };
            let image = w.image(over, &mut each, &sort);
            Meant::answer(image, to, w)
        })
    }

    /// Each element of the tuple `value` read as `steps` says.
    fn coerced_tuple(
        &mut self,
        steps: &[Coercion],
        value: &Meant<'m, W>,
        (from, to): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let Some(from_elems) = self.shape(from)?.tuple_elems().map(<[TyId]>::to_vec) else {
            return Err(Why::Fault(CheckerFault::UnexpectedForm));
        };
        let Some(to_elems) = self.shape(to)?.tuple_elems().map(<[TyId]>::to_vec) else {
            return Err(Why::Fault(CheckerFault::UnexpectedForm));
        };
        if from_elems.len() != to_elems.len() || from_elems.len() != steps.len() {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        }
        let mut parts = Vec::with_capacity(steps.len());
        for (idx, ((step, from_ty), to_ty)) in
            steps.iter().zip(from_elems).zip(to_elems).enumerate()
        {
            let read = self.read_tuple_index(value.clone(), idx, from, w)?;
            parts.push(self.coerced(step, read, (from_ty, to_ty), at, w)?);
        }
        self.tuple_made(to, parts, w)
    }

    /// The map of `to` of the keys of `value`, each as `key` reads it, and
    /// what it holds at each, as `held` reads it: a map made of the same
    /// keys, each holding its value so read. Where two keys are read as one
    /// and hold different values, what it holds there is not known.
    pub(super) fn pairs_read(
        &mut self,
        value: Meant<'m, W>,
        to: TyId,
        at: NodeRef,
        (mut key, mut held): (
            impl FnMut(&mut Self, Meant<'m, W>, &mut W) -> Meaning<'m, W>,
            impl FnMut(&mut Self, Meant<'m, W>, &mut W) -> Meaning<'m, W>,
        ),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (source, target) = (self.shape(value.ty)?, self.shape(to)?);
        let (Shape::Map(from_key, from_held), Shape::Map(to_key, to_held)) = (&*source, &*target)
        else {
            return Err(Why::Fault(CheckerFault::UnexpectedForm));
        };
        let mut fold = Fold::Unfolded;
        if let Some(known) = value.whole() {
            let Value::Map(pairs) = known else {
                return Err(Why::Fault(CheckerFault::UnexpectedForm));
            };
            let mut each = BTreeMap::new();
            let mut whole = true;
            for (k, v) in pairs {
                let k = Meant::known(Interim::from(k.clone()), self.resolved(*from_key));
                let k = key(self, k, w)?;
                let v = Meant::known(Interim::from(v.clone()), self.resolved(*from_held));
                let v = held(self, v, w)?;
                let (Some(k), Some(v)) = (k.whole(), v.whole()) else {
                    whole = false;
                    break;
                };
                let other = each.insert(k.clone(), v.clone());
                if other.is_some_and(|other| other != *v) {
                    whole = false;
                    break;
                }
            }
            if whole {
                fold = Fold::Known(known_of(Value::Map(each), to));
            }
        }
        fold.or_ask(|| {
            let sort = self.sort_of(to, w)?;
            let made = w.choose(&sort, Vec::new(), false);
            // A map whose keys are read another way is a map of its own.
            if !self.one_sort(*from_key, *to_key)? {
                return Meant::answer(made, to, w);
            }
            let whole = self.value(value, w)?;
            let (keys, key_sort) = self.map_keys(whole.clone(), *from_key, w)?;
            let (made_keys, _) = self.map_keys(made.clone(), *from_key, w)?;
            let same_keys = w.equal(made_keys, keys.clone(), &key_sort);
            let over = w.over_collection(keys, &key_sort);
            let scope = self.plain_scope(at);
            let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
                self.in_member_truth(&scope, members, w, |s, w| {
                    let key = members
                        .first()
                        .ok_or(Why::Fault(CheckerFault::MalformedTerm))?;
                    let was = s.map_get(whole.clone(), key.clone(), *from_held, w)?;
                    let was = Meant::answer(was, s.resolved(*from_held), w)?;
                    let read = held(s, was, w)?;
                    let now = s.map_get(made.clone(), key.clone(), *to_held, w)?;
                    let now = Meant::answer(now, s.resolved(*to_held), w)?;
                    s.equal(read, now, at, w)
                })
            };
            let each = w.every(over, 1, &mut each);
            let holds = truths::both(same_keys, &each, w);
            let given = Given::new(GivenOf::Built, None, self.model);
            self.assume(Ok(holds), given, w);
            Meant::answer(made, to, w)
        })
    }

    /// The keys of the map `map`, whose keys are of the type `key`, as a
    /// set, with its sort.
    pub(super) fn map_keys(
        &mut self,
        map: W::Value,
        key: TyId,
        w: &mut W,
    ) -> Result<(W::Value, W::Sort), Why> {
        let element = self.sort_of(key, w)?;
        let sort = w.set_sort(&element);
        let keys = w.keys(map, &sort);
        Ok((unread(keys, key)?, sort))
    }

    /// The value the map `map` holds at the key `key`, of the type `held`.
    pub(super) fn map_get(
        &mut self,
        map: W::Value,
        key: W::Value,
        held: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        self.held_by(held, |w, sort| w.lookup(map, key, sort), w)
    }

    /// A value of an enum, read as the node of the variant it is.
    fn coerced_variant(
        &mut self,
        value: Meant<'m, W>,
        (from, to): (TyId, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let origin = Rc::new((value.clone(), from));
        let meant = self.folded(
            [value],
            to,
            |[value]| {
                let Value::Variant(fields) = value else {
                    return Err(NoValue::Unread(from));
                };
                Ok(Value::Node(Holder::Decl(fields.of().symbol())))
            },
            |s, [value], w| {
                let mut variants = s.variants_of(from)?.into_iter();
                let next = |s: &mut Self, w: &mut W| {
                    let variant = variants.next()?;
                    Some(
                        s.is_variant(value.clone(), variant, from, w)
                            .and_then(|is| {
                                s.case_of(
                                    is,
                                    |s, w| {
                                        let sort = s.sort_of(to, w)?;
                                        let node = w.opaque(
                                            &sort,
                                            Token::new(EvalValue::Node(Holder::Decl(
                                                variant.symbol(),
                                            ))),
                                        );
                                        Meant::answer(node, to, w)
                                    },
                                    w,
                                )
                            }),
                    )
                };
                let chosen = s.first_holding(to, true, next, w)?;
                s.value(chosen, w)
            },
            w,
        )?;
        Ok(if meant.whole().is_none() {
            meant.of_enum(origin)
        } else {
            meant
        })
    }

    /// `meant`, read as a value of `to`: an int where a ratio is asked is
    /// the ratio, and any other is as it is.
    pub(super) fn fitted_to(&mut self, meant: Meant<'m, W>, to: TyId, w: &mut W) -> Meaning<'m, W> {
        let (from, to) = (self.resolved(meant.ty), self.resolved(to));
        let (source, target) = (self.shape(from)?, self.shape(to)?);
        if !(matches!(&*source, Shape::Int) && matches!(&*target, Shape::Ratio))
            || meant.known_part().is_some()
        {
            return Ok(meant.retyped(to));
        }
        let (int, ratio) = (self.sort_of(from, w)?, self.sort_of(to, w)?);
        let value = self.value(meant, w)?;
        Meant::answer(w.inject(value, &int, &ratio), to, w)
    }

    /// `meant` read as a value of `ty` where `ty` is of its own type's
    /// sort, and kept at its own type otherwise.
    pub(super) fn read_at(&mut self, meant: Meant<'m, W>, ty: TyId) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        if self.one_sort(meant.ty, ty)? {
            Ok(meant.retyped(ty))
        } else {
            Ok(meant)
        }
    }

    /// Whether values of the types `a` and `b` are of one sort, held there
    /// alike: of one shape, and of one family and arguments where it is
    /// data, which either both or neither has a sort of its own for, as
    /// [`Self::folds`] says.
    pub(super) fn one_sort(&mut self, a: TyId, b: TyId) -> Result<bool, Why> {
        self.one_sort_in(a, b, &mut Vec::new())
    }

    /// The same, where each pair of types in `seen` is compared already.
    fn one_sort_in(&mut self, a: TyId, b: TyId, seen: &mut Vec<(TyId, TyId)>) -> Result<bool, Why> {
        let (a, b) = (self.resolved(a), self.resolved(b));
        if a == b || seen.contains(&(a, b)) {
            return Ok(true);
        }
        let (left, right) = (self.shape(a)?, self.shape(b)?);
        Ok(match &*left {
            Shape::Truth => matches!(&*right, Shape::Truth),
            Shape::Int => matches!(&*right, Shape::Int),
            Shape::Ratio => matches!(&*right, Shape::Ratio),
            Shape::Text => matches!(&*right, Shape::Text),
            Shape::List(x) => match &*right {
                Shape::List(y) => self.one_sort_in(*x, *y, seen)?,
                Shape::Truth
                | Shape::Int
                | Shape::Ratio
                | Shape::Text
                | Shape::Set(_)
                | Shape::Map(..)
                | Shape::Finite(_)
                | Shape::Opaque(_)
                | Shape::Data { .. } => false,
            },
            Shape::Set(x) => match &*right {
                Shape::Set(y) => self.one_sort_in(*x, *y, seen)?,
                Shape::Truth
                | Shape::Int
                | Shape::Ratio
                | Shape::Text
                | Shape::List(_)
                | Shape::Map(..)
                | Shape::Finite(_)
                | Shape::Opaque(_)
                | Shape::Data { .. } => false,
            },
            Shape::Map(k1, v1) => match &*right {
                Shape::Map(k2, v2) => {
                    self.one_sort_in(*k1, *k2, seen)? && self.one_sort_in(*v1, *v2, seen)?
                }
                Shape::Truth
                | Shape::Int
                | Shape::Ratio
                | Shape::Text
                | Shape::List(_)
                | Shape::Set(_)
                | Shape::Finite(_)
                | Shape::Opaque(_)
                | Shape::Data { .. } => false,
            },
            Shape::Finite(x) => match &*right {
                Shape::Finite(y) => x == y,
                Shape::Truth
                | Shape::Int
                | Shape::Ratio
                | Shape::Text
                | Shape::List(_)
                | Shape::Set(_)
                | Shape::Map(..)
                | Shape::Opaque(_)
                | Shape::Data { .. } => false,
            },
            Shape::Opaque(x) => match &*right {
                Shape::Opaque(y) => x.same_sort(y),
                Shape::Truth
                | Shape::Int
                | Shape::Ratio
                | Shape::Text
                | Shape::List(_)
                | Shape::Set(_)
                | Shape::Map(..)
                | Shape::Finite(_)
                | Shape::Data { .. } => false,
            },
            Shape::Data { .. } => self.data_alike((a, &left), (b, &right), seen)?,
        })
    }

    /// Whether values of two types of these shapes, the first of data, are of one sort.
    fn data_alike(
        &mut self,
        (a, left): (TyId, &Shape),
        (b, right): (TyId, &Shape),
        seen: &mut Vec<(TyId, TyId)>,
    ) -> Result<bool, Why> {
        let (
            Shape::Data { of, args, arms },
            Shape::Data {
                of: of_other,
                args: args_other,
                arms: arms_other,
            },
        ) = (left, right)
        else {
            return Ok(false);
        };
        seen.push((a, b));
        Ok(of == of_other
            && self.folds(a)? == self.folds(b)?
            && self.same_data_args(args.as_deref(), args_other.as_deref(), seen)?
            && (left.arms().zip(right.arms())).is_none_or(|(a, b)| self.arms_alike(a, b))
            && self.parts_alike(*of, (arms, arms_other), seen)?)
    }

    /// Whether each arm of a sum of `a` stands where the arm of one sort
    /// with it stands in a sum of `b`: two arms of one sort, as a text and a
    /// path are, are told apart by their place alone. A value that two arms
    /// of either have may be at another in the other, by what refines them.
    fn arms_alike(&self, a: &[TyId], b: &[TyId]) -> bool {
        let signed = self.model.signed();
        let types = signed.types();
        let place =
            |of: TyId| (b.iter()).position(|one| types.unrefined(*one) == types.unrefined(of));
        (a.iter().enumerate()).all(|(nth, one)| place(*one).is_none_or(|at| at == nth))
            && !signed.arms_share(a)
            && !signed.arms_share(b)
    }

    /// Whether two data shapes' type-argument lists are of one sort
    /// pairwise. A variant's own type gives none, as an enum that takes none does.
    fn same_data_args(
        &mut self,
        a1: Option<&[TyId]>,
        a2: Option<&[TyId]>,
        seen: &mut Vec<(TyId, TyId)>,
    ) -> Result<bool, Why> {
        match (a1, a2) {
            (None, None | Some([])) | (Some([]), None) => Ok(true),
            (Some(x), Some(y)) if x.len() == y.len() => {
                let mut same = true;
                for (one, other) in x.iter().zip(y) {
                    same &= self.one_sort_in(*one, *other, seen)?;
                }
                Ok(same)
            }
            (Some(_) | None, Some(_)) | (Some(_), None) => Ok(false),
        }
    }

    /// Whether each part that the record or enum `of` is laid out with in the first of `laid`
    /// is of one sort with that in the second: a sum with a type parameter as an arm may stand
    /// in another order at other arguments.
    fn parts_alike(
        &mut self,
        of: FamilyOf,
        laid: (&[LaidArm], &[LaidArm]),
        seen: &mut Vec<(TyId, TyId)>,
    ) -> Result<bool, Why> {
        let generic = match of {
            FamilyOf::Record(of) => Generic::Record(of),
            FamilyOf::Enum(of) => Generic::Enum(of),
            FamilyOf::Variant(_) | FamilyOf::Optional | FamilyOf::Sum(_) | FamilyOf::Tuple(_) => {
                return Ok(true);
            }
        };
        // One that grows has no end of parts to compare, and the domain has no sort for it.
        if self.model.signed().grows(generic) {
            return Ok(true);
        }
        for ((_, one), (_, other)) in laid.0.iter().zip(laid.1) {
            for ((_, part), (_, part_other)) in one.iter().zip(other) {
                if !self.one_sort_in(*part, *part_other, seen)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// The negation of a truth `value`, preserving a known boolean across domains.
    pub(super) fn negate_truth(value: Meant<'m, W>, truth_ty: TyId, w: &mut W) -> Meaning<'m, W> {
        if let Some(known) = value.known_truth()? {
            return Ok(known_of(Value::Truth(!known), truth_ty));
        }
        let truth = value.into_truth(w)?;
        Meant::answer_truth(w.not(truth), truth_ty, w)
    }

    /// That the pattern `pat` takes `value`, of `on`'s type, with what it
    /// binds put in `binds`.
    pub(super) fn takes(
        &mut self,
        on: Against,
        value: Meant<'m, W>,
        pat: PatRef<'m>,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        match pat.form() {
            Pat::Wild => Ok(known_of(Value::Truth(true), truth_ty)),
            Pat::Bind(local) => {
                let value = self.read_at(value, on.ty)?;
                let bound = self.narrowed(value, local.ty(), on.at, w)?;
                binds.bind(local, LocalBound::Value(bound));
                Ok(known_of(Value::Truth(true), truth_ty))
            }
            Pat::Test(test, _) => self.takes_test(on, value, &test, pat, binds, w),
            Pat::Any(pats) => {
                let mut any = known_of(Value::Truth(false), truth_ty);
                for one in &pats {
                    any = self.joined(
                        Logic::Or,
                        Ok(any),
                        |s, w| s.takes(on, value.clone(), *one, binds, w),
                        truth_ty,
                        w,
                    )?;
                }
                Ok(any)
            }
            Pat::Error(why) => Err(Why::Error(why)),
        }
    }

    /// That the test `test` of the pattern `pat` takes `value`.
    fn takes_test(
        &mut self,
        on: Against,
        value: Meant<'m, W>,
        test: &Test<Viewed<'m>>,
        pat: PatRef<'m>,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let subject = value.clone().retyped(self.resolved(on.ty));
        if let Some(held) = self.shape(on.ty)?.held() {
            let unwrap = match test {
                Test::Written(Written::None) | Test::InType(..) => false,
                Test::Value(term) => self.shape(term.ty())?.held().is_none(),
                Test::Written(_)
                | Test::Arm(..)
                | Test::Number(..)
                | Test::List(..)
                | Test::Tuple(..) => true,
            };
            if unwrap {
                let is = self.optional_is(value.clone(), on.ty, w)?;
                let inner = Against { ty: held, ..on };
                return self.joined(
                    Logic::And,
                    Ok(is),
                    |s, w| {
                        let there = s.optional_part(value, on.ty, w)?;
                        s.takes_test(inner, there, test, pat, binds, w)
                    },
                    truth_ty,
                    w,
                );
            }
        }
        match test {
            Test::Value(term) => {
                let named = self.meant(*term, w)?;
                self.equal_meaning(subject, named, on.at, w)
            }
            Test::Written(written) => self.takes_lit(on, subject, written, w),
            Test::Arm(of, fields) => match of {
                Constructed::Record(record) => match self.shape(on.ty)?.arms() {
                    // A record of an arm of a sum is taken where the value is at that arm.
                    Some(arms) => {
                        let arms = arms.to_vec();
                        let types = self.model.signed().types();
                        let symbols = self.model.signed().names().symbols();
                        let nth = (arms.iter()).position(|arm| {
                            types
                                .ty(*arm)
                                .arm_takes(ArmPattern::Record(*record), symbols)
                        });
                        self.takes_arm(on, value, (&arms, nth), pat, binds, w)
                    }
                    None => self.takes_fields(on, value, fields, binds, w),
                },
                Constructed::Variant(variant) => {
                    self.takes_variant(on, value, (*variant, fields), pat, binds, w)
                }
            },
            Test::Number(low, high) => self.takes_number(on, subject, low, high.as_ref(), w),
            Test::InType(bound, ty) => {
                let value = self.read_at(value, on.ty)?;
                let matched = self.in_type(&value, *ty, on.at, w)?;
                self.bind_if_matched(matched, value, *bound, (on.at, binds), w)
            }
            Test::List(items, rest) => self.takes_list(on, &value, items, *rest, binds, w),
            Test::Tuple(items) => self.takes_tuple(on, &value, items, pat, binds, w),
        }
    }

    /// Binds `bound` to `value` narrowed to its type only where `matched` is not known false.
    fn bind_if_matched(
        &mut self,
        matched: Meant<'m, W>,
        value: Meant<'m, W>,
        bound: Option<LocalRef<'m>>,
        (at, binds): (NodeRef, &mut Binds<LocalRef<'m>, LocalBound<'m, W>>),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let Some(local) = bound else {
            return Ok(matched);
        };
        let truth_ty = self.truth_ty()?;
        self.joined(
            Logic::And,
            Ok(matched),
            |s, w| {
                let narrowed = s.narrowed(value, local.ty(), at, w)?;
                binds.bind(local, LocalBound::Value(narrowed));
                Ok(known_of(Value::Truth(true), truth_ty))
            },
            truth_ty,
            w,
        )
    }

    /// That the written value `written` is `subject`.
    fn takes_lit(
        &mut self,
        on: Against,
        subject: Meant<'m, W>,
        written: &Written<Viewed<'m>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(on.ty);
        let truth_ty = self.truth_ty()?;
        let written = match written {
            Written::Truth(holds) => Meant::known(Interim::from(Value::Truth(*holds)), ty),
            Written::Text(text) => {
                let text = Value::text(text.clone());
                self.wrote(&text);
                Meant::known(Interim::from(text), ty)
            }
            Written::Number(number) => self.pattern_number(false, number.value, number.unit, ty)?,
            // A value of no optional is never `none`.
            Written::None => {
                let shape = self.shape(ty)?;
                if shape.held().is_some() {
                    let present = self.optional_is(subject, ty, w)?;
                    return Self::negate_truth(present, truth_ty, w);
                }
                let is_none = matches!(&*shape, Shape::Opaque(OpaqueOf::None));
                return Ok(known_of(Value::Truth(is_none), truth_ty));
            }
            Written::Template(_)
            | Written::Name(_)
            | Written::Member(_)
            | Written::Type(_)
            | Written::Check(_)
            | Written::EmptyMap => {
                return Err(Why::Fault(CheckerFault::MalformedTerm));
            }
        };
        self.equal_meaning(subject, written, on.at, w)
    }

    /// The number a pattern writes, of the type `ty` of its subject.
    fn pattern_number(
        &mut self,
        negative: bool,
        value: Decimal,
        unit: Option<UnitId>,
        ty: TyId,
    ) -> Meaning<'m, W> {
        let out_of_range = Why::Fault(CheckerFault::MalformedTerm);
        let n = Rational::try_from(value).map_err(|_| out_of_range.clone())?;
        let n = if negative {
            n.checked_neg().map_err(|_| out_of_range.clone())?
        } else {
            n
        };
        let n = match unit {
            None => n,
            Some(unit) => match self.model.signed().shapes().unit_scale(unit) {
                Some(Ok(scale)) => n.checked_mul(scale).map_err(|_| out_of_range)?,
                Some(Err(why)) => return Err(Why::Error(why.clone())),
                None => return Err(Why::Fault(CheckerFault::MalformedTerm)),
            },
        };
        let n = Value::Num(n);
        self.wrote(&n);
        Ok(Meant::known(Interim::from(n), self.resolved(ty)))
    }

    /// That the number test `(low, high)` takes `subject`.
    fn takes_number(
        &mut self,
        on: Against,
        subject: Meant<'m, W>,
        low: &PatNum,
        high: Option<&PatNum>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let num =
            |s: &mut Self, num: &PatNum| s.pattern_number(num.negative, num.value, num.unit, on.ty);
        let low = num(self, low)?;
        let Some(high) = high else {
            return self.equal_meaning(subject, low, on.at, w);
        };
        let high = num(self, high)?;
        let truth_ty = self.truth_ty()?;
        let above = self.number_order_meaning(false, low, subject.clone(), w);
        self.joined(
            Logic::And,
            above,
            |s, w| s.number_order_meaning(false, subject, high, w),
            truth_ty,
            w,
        )
    }

    /// That each field's pattern of `fields` takes what `subject`, the
    /// value `on` says, carries in that field.
    fn takes_fields(
        &mut self,
        on: Against,
        subject: Meant<'m, W>,
        fields: &[(FieldId, PatRef<'m>)],
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let mut all = known_of(Value::Truth(true), truth_ty);
        let subject = subject.retyped(self.resolved(on.ty));
        for (field, field_pat) in fields {
            all = self.joined(
                Logic::And,
                Ok(all),
                |s, w| {
                    let ty = s.field_ty(*field, on.ty)?;
                    let read = s.read_field(subject.clone(), *field, on.ty, w)?;
                    let inner = Against { ty, ..on };
                    s.takes(inner, read, *field_pat, binds, w)
                },
                truth_ty,
                w,
            )?;
        }
        Ok(all)
    }

    /// That the variant pattern `(variant, fields)` takes `subject`.
    fn takes_variant(
        &mut self,
        on: Against,
        subject: Meant<'m, W>,
        (variant, fields): (VariantId, &[(FieldId, PatRef<'m>)]),
        pat: PatRef<'m>,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let shape = self.shape(on.ty)?;
        // A variant of an arm of a sum is taken where the value is at that arm.
        if let Some(arms) = shape.arms() {
            let types = self.model.signed().types();
            let symbols = self.model.signed().names().symbols();
            // The arm that holds the variant: its enum's, or the arm that is it.
            let nth = (arms.iter()).position(|arm| {
                types
                    .ty(*arm)
                    .arm_takes(ArmPattern::Variant(variant), symbols)
            });
            return self.takes_arm(on, subject, (arms, nth), pat, binds, w);
        }
        // An op's own variant is taken where it is that variant, by what it carries.
        if let Shape::Data {
            of: FamilyOf::Variant(own),
            ..
        } = &*shape
        {
            if *own != variant {
                return Ok(known_of(Value::Truth(false), truth_ty));
            }
            return self.takes_fields(on, subject, fields, binds, w);
        }
        let is = self.is_variant(subject.clone(), variant, on.ty, w)?;
        // The fields of a variant are taken of what the value carries.
        self.joined(
            Logic::And,
            Ok(is),
            |s, w| {
                let mut all = known_of(Value::Truth(true), truth_ty);
                for (field, field_pat) in fields {
                    if matches!(field_pat.form(), Pat::Wild) {
                        continue;
                    }
                    all = s.joined(
                        Logic::And,
                        Ok(all),
                        |s, w| {
                            let carried = (variant, *field);
                            let carried =
                                s.read_variant_field(subject.clone(), on.ty, carried, w)?;
                            let inner = Against {
                                ty: carried.ty,
                                ..on
                            };
                            s.takes(inner, carried, *field_pat, binds, w)
                        },
                        truth_ty,
                        w,
                    )?;
                }
                Ok(all)
            },
            truth_ty,
            w,
        )
    }

    /// Whether the variant or record pattern `pat` takes `subject`, a value
    /// of the sum `on`: at the arm `nth` that holds the variant's enum or is
    /// the record, the pattern takes the value there.
    fn takes_arm(
        &mut self,
        on: Against,
        subject: Meant<'m, W>,
        (arms, nth): (&[TyId], Option<usize>),
        pat: PatRef<'m>,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        // No arm holds what the pattern tests, so no value of the sum is it.
        let Some(nth) = nth else {
            return Ok(known_of(Value::Truth(false), truth_ty));
        };
        let is = self.sum_is(subject.clone(), on.ty, nth, w)?;
        let inner = Against {
            ty: arms
                .get(nth)
                .copied()
                .ok_or(Why::Fault(CheckerFault::MalformedTerm))?,
            ..on
        };
        self.joined(
            Logic::And,
            Ok(is),
            |s, w| {
                let there = s.sum_part(subject, on.ty, nth, w)?;
                s.takes(inner, there, pat, binds, w)
            },
            truth_ty,
            w,
        )
    }

    /// Whether the tuple pattern `items` takes `subject`: each element at its
    /// index is taken by the corresponding sub-pattern.
    fn takes_tuple(
        &mut self,
        on: Against,
        subject: &Meant<'m, W>,
        items: &[PatRef<'m>],
        pat: PatRef<'m>,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let shape = self.shape(on.ty)?;
        if let Some(arms) = shape.arms().map(<[TyId]>::to_vec) {
            let types = self.model.signed().types();
            let symbols = self.model.signed().names().symbols();
            let tuple = ArmPattern::Tuple(items.len());
            let matching: Vec<usize> = (arms.iter().enumerate())
                .filter_map(|(nth, arm)| types.ty(*arm).arm_takes(tuple, symbols).then_some(nth))
                .collect();
            let mut any = known_of(Value::Truth(false), truth_ty);
            for nth in matching {
                let is = self.sum_is(subject.clone(), on.ty, nth, w)?;
                let inner = Against {
                    ty: arms[nth],
                    ..on
                };
                any = self.joined(
                    Logic::Or,
                    Ok(any),
                    |s, w| {
                        s.joined(
                            Logic::And,
                            Ok(is),
                            |s, w| {
                                let there = s.sum_part(subject.clone(), on.ty, nth, w)?;
                                s.takes(inner, there, pat, binds, w)
                            },
                            truth_ty,
                            w,
                        )
                    },
                    truth_ty,
                    w,
                )?;
            }
            return Ok(any);
        }
        let Some(elems) = shape.tuple_elems().map(<[TyId]>::to_vec) else {
            return Ok(known_of(Value::Truth(false), truth_ty));
        };
        if elems.len() != items.len() {
            return Ok(known_of(Value::Truth(false), truth_ty));
        }
        let subject = subject.clone().retyped(self.resolved(on.ty));
        let mut all = known_of(Value::Truth(true), truth_ty);
        for (idx, (elem_ty, item_pat)) in elems.into_iter().zip(items).enumerate() {
            if matches!(item_pat.form(), Pat::Wild) {
                continue;
            }
            all = self.joined(
                Logic::And,
                Ok(all),
                |s, w| {
                    let read = s.read_tuple_index(subject.clone(), idx, on.ty, w)?;
                    let inner = Against { ty: elem_ty, ..on };
                    s.takes(inner, read, *item_pat, binds, w)
                },
                truth_ty,
                w,
            )?;
        }
        Ok(all)
    }

    /// Whether the list pattern `(items, rest)` takes `subject`: it is as
    /// long as the items, or longer where a rest is taken, its element at
    /// each place is taken by the item there, and the rest is the list
    /// after them.
    fn takes_list(
        &mut self,
        on: Against,
        subject: &Meant<'m, W>,
        items: &[PatRef<'m>],
        rest: Option<PatRef<'m>>,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let element = self.element_of(on.ty)?;
        let (element_ty, list_ty) = (self.resolved(element), self.resolved(on.ty));
        let number = |w: &mut W, n: usize| {
            let int = w.int_sort();
            w.number(Rational::from(i128::try_from(n).unwrap_or(i128::MAX)), &int)
        };
        let fits = if let Some(parts) = subject.listed() {
            let matches = match rest {
                None => parts.len() == items.len(),
                Some(_) => parts.len() >= items.len(),
            };
            known_of(Value::Truth(matches), truth_ty)
        } else {
            self.folded_truth(
                [subject.clone()],
                truth_ty,
                |[list]| {
                    let Value::List(all) = list else {
                        return Err(NoValue::Unread(on.ty));
                    };
                    Ok(match rest {
                        None => all.len() == items.len(),
                        Some(_) => all.len() >= items.len(),
                    })
                },
                |s, [subject], w| {
                    let int = w.int_sort();
                    let list = s.value(subject, w)?;
                    let count = number(w, items.len());
                    let length = unread(w.length(list, &int), on.ty)?;
                    Ok(match rest {
                        None => w.equal(length, count, &int),
                        Some(_) => w.at_most(count, length, &int),
                    })
                },
                w,
            )?
        };
        self.joined(
            Logic::And,
            Ok(fits),
            |s, w| {
                let mut taken = known_of(Value::Truth(true), truth_ty);
                for (nth, item) in items.iter().enumerate() {
                    taken = s.joined(
                        Logic::And,
                        Ok(taken),
                        |s, w| {
                            let one = s.list_nth_meaning(subject, nth, element, element_ty, w)?;
                            s.takes(Against { ty: element, ..on }, one, *item, binds, w)
                        },
                        truth_ty,
                        w,
                    )?;
                }
                if let Some(rest) = rest {
                    taken = s.joined(
                        Logic::And,
                        Ok(taken),
                        |s, w| {
                            let tail =
                                s.list_tail_meaning(subject, items.len(), on.ty, list_ty, w)?;
                            s.takes(on, tail, rest, binds, w)
                        },
                        truth_ty,
                        w,
                    )?;
                }
                Ok(taken)
            },
            truth_ty,
            w,
        )
    }

    fn list_nth_meaning(
        &mut self,
        subject: &Meant<'m, W>,
        nth: usize,
        element: TyId,
        element_ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(parts) = subject.listed() {
            return parts
                .get(nth)
                .map(|part| part.meant.clone().retyped(element_ty))
                .ok_or_else(|| Why::from(NoValue::Unread(element)));
        }
        self.folded(
            [subject.clone()],
            element_ty,
            |[list]| {
                let Value::List(all) = list else {
                    return Err(NoValue::Unread(element));
                };
                all.get(nth).cloned().ok_or(NoValue::Unread(element))
            },
            |s, [subject], w| {
                let int = w.int_sort();
                let list = s.value(subject, w)?;
                let place = w.number(
                    Rational::from(i128::try_from(nth).unwrap_or(i128::MAX)),
                    &int,
                );
                s.list_element(list, place, element, w)
            },
            w,
        )
    }

    fn list_tail_meaning(
        &mut self,
        subject: &Meant<'m, W>,
        skip: usize,
        list_raw_ty: TyId,
        list_ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(parts) = subject.listed() {
            let tail = parts.get(skip..).unwrap_or_default();
            if tail.is_empty() {
                return Ok(known_of(Value::List(Vec::new().into()), list_ty));
            }
            let meants: Vec<Meant<'m, W>> = tail.iter().map(|part| part.meant.clone()).collect();
            if let Some(values) = all_known(&meants) {
                return Ok(known_of(
                    Value::List(values.into_iter().cloned().collect()),
                    list_ty,
                ));
            }
            let list_sort = self.sort_of(list_raw_ty, w)?;
            let values: Vec<W::Value> = tail.iter().map(|part| part.value.clone()).collect();
            return Ok(
                Meant::answer(w.list(&list_sort, values), list_ty, w)?.listed_of(tail.to_vec())
            );
        }
        self.folded(
            [subject.clone()],
            list_ty,
            |[list]| {
                let Value::List(all) = list else {
                    return Err(NoValue::Unread(list_raw_ty));
                };
                let tail = all.get(skip..).unwrap_or_default();
                Ok(Value::List(tail.into()))
            },
            |s, [subject], w| {
                let int = w.int_sort();
                let list_sort = s.sort_of(list_raw_ty, w)?;
                let list = s.value(subject, w)?;
                let count = w.number(
                    Rational::from(i128::try_from(skip).unwrap_or(i128::MAX)),
                    &int,
                );
                unread(w.drop(list, count, &list_sort), list_raw_ty)
            },
            w,
        )
    }

    /// The element of the list `list` at `place`, where the list has one.
    pub(super) fn list_element(
        &mut self,
        list: W::Value,
        place: W::Value,
        element: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        self.held_by(element, |w, sort| w.nth(list, place, sort), w)
    }

    /// That each pattern in `cases` takes its paired subject, leaving bindings in scope.
    pub(super) fn take_all(
        &mut self,
        cases: &[(TermRef<'m>, PatRef<'m>)],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let mut all = known_of(Value::Truth(true), truth_ty);
        for (subject, pat) in cases {
            all = self.joined(
                Logic::And,
                Ok(all),
                |s, w| {
                    let value = s.meant(*subject, w)?;
                    let on = Against::of(*subject);
                    s.tried(|s, binds| s.takes(on, value, *pat, binds, w))
                },
                truth_ty,
                w,
            )?;
        }
        Ok(all)
    }

    /// That `value` is a member of the domain `of`, compared at `common`.
    pub(super) fn member(
        &mut self,
        value: Meant<'m, W>,
        of: Domain<Viewed<'m>>,
        common: &Common,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        match of {
            Domain::Collection(held) => {
                let held = self.meant(held, w)?;
                self.in_collection(value, held, common, at, w)
            }
            Domain::Type(ty) => self.in_type(&value, ty, at, w)?.into_truth(w),
            Domain::Range(range) => {
                let low = self.meant(range.low, w)?;
                let high = self.meant(range.high, w)?;
                let above = self.number_order(false, low, value.clone(), w)?;
                let below = self.number_order(false, value, high, w)?;
                Ok(truths::all(vec![above, below], w))
            }
        }
    }

    /// That `value` is a member of the collection `held`, where it and a
    /// member are compared as `common` says.
    pub(super) fn in_collection(
        &mut self,
        value: Meant<'m, W>,
        held: Meant<'m, W>,
        common: &Common,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let held_ty = held.ty;
        self.folded_test(
            [value, held],
            |[one, of]| one.member(of, common, held_ty),
            |s, [value, held], w| {
                let sort = s.sort_of(held.ty, w)?;
                let element = s.element_of(held.ty)?;
                let is_one = s.one_sort(value.ty, element)?;
                let by_fields = match common {
                    Common::Fields { at, fields } if !is_one => Some((at, fields)),
                    _ => None,
                };
                let Some((common_ty, fields)) = by_fields else {
                    let value = s.fitted_to(value, element, w)?;
                    let (value, held) = (s.value(value, w)?, s.value(held, w)?);
                    return Ok(w.member(value, held, &sort));
                };
                // A member is one whose compared fields are the value's.
                let ty = s.resolved(*common_ty);
                let held = s.value(held, w)?;
                let over = w.over_collection(held, &sort);
                let scope = s.plain_scope(at);
                let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
                    s.in_member_truth(&scope, &[], w, |s, w| {
                        let member = members
                            .first()
                            .ok_or(Why::Fault(CheckerFault::MalformedTerm))?;
                        let member = Meant::answer(member.clone(), ty, w)?;
                        s.same_fields(&value, &member, (ty, fields), at, w)
                    })
                };
                Ok(w.some(over, 1, &mut each))
            },
            w,
        )
    }

    /// That `member` has each of `fields` as `value` has it.
    fn same_fields(
        &mut self,
        value: &Meant<'m, W>,
        member: &Meant<'m, W>,
        (ty, fields): (TyId, &[FieldId]),
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut all = Vec::with_capacity(fields.len());
        let value = value.clone().retyped(ty);
        for field in fields {
            let mine = self.read_field(value.clone(), *field, ty, w)?;
            let theirs = self.read_field(member.clone(), *field, ty, w)?;
            all.push(self.equal(mine, theirs, at, w)?);
        }
        Ok(truths::all(all, w))
    }

    /// That the number `a` is below `b`, or is `b` too where `strict` is
    /// false: both numbers, read at one sort.
    pub(super) fn number_order(
        &mut self,
        strict: bool,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        self.number_order_meaning(strict, a, b, w)?.into_truth(w)
    }

    fn number_order_meaning(
        &mut self,
        strict: bool,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let own = a.ty;
        let truth_ty = self.truth_ty()?;
        self.reads_into([&a, &b]);
        self.folded_truth(
            [a, b],
            truth_ty,
            |[x, y]| {
                let ordered = if strict { x.less(y) } else { x.at_most(y) };
                ordered.ok_or(NoValue::Unread(own))
            },
            |s, [a, b], w| {
                let wide = if matches!(&*s.shape(a.ty)?, Shape::Int) {
                    b.ty
                } else {
                    a.ty
                };
                let sort = s.sort_of(wide, w)?;
                let (a, b) = (s.fitted_to(a, wide, w)?, s.fitted_to(b, wide, w)?);
                let (a, b) = (s.value(a, w)?, s.value(b, w)?);
                Ok(if strict {
                    w.less(a, b, &sort)
                } else {
                    w.at_most(a, b, &sort)
                })
            },
            w,
        )
    }

    /// The refinement `refine` of `value`, as the design states it.
    pub(super) fn refinement(
        &mut self,
        refine: RefineId,
        value: Meant<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        if let Some(are_apart) = self.are_apart(refine, &value) {
            return Ok(w.truth_of(are_apart));
        }
        let meant = self.in_refinement(refine, value, |s, says| s.meant(says, w))?;
        meant?.into_truth(w)
    }

    /// Whether no two members of `value`, a collection a case holds, share the value of a field
    /// by which `refine` tells them apart, reading that field alone: none where `refine` says
    /// something else, or where a member is not known.
    fn are_apart(&self, refine: RefineId, value: &Meant<'m, W>) -> Option<bool> {
        let fields = self.model.signed().shapes().apart_by(refine);
        let case = self.case.as_ref().filter(|_| !fields.is_empty())?;
        let members = value.known_members()?;
        Some(fields.iter().all(|field| {
            case.read_field(*field);
            let values: BTreeSet<_> = members.iter().map(|one| one.field(*field)).collect();
            values.len() == members.len()
        }))
    }

    /// What the refinement `refine` says of `value`, which is asked whether it is of the
    /// type refined.
    pub(super) fn refined(
        &mut self,
        refine: RefineId,
        value: Meant<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.asking(|s| s.in_refinement(refine, value, |s, says| s.meant(says, w))?)
    }

    /// What `read` gives, which asks a value whether it is of a type: only what reaches
    /// the part read here shows of it what the type's conditions rest on.
    pub(super) fn asking<R>(&mut self, read: impl FnOnce(&mut Self) -> R) -> R {
        let rests = (self.rests_here(true), self.reaches);
        self.reheaded(self.head().clone().resting(rests), read)
    }

    /// What `with` gives of what the refinement `refine` says, in a frame where its own
    /// value is `value`.
    ///
    /// # Errors
    /// The refinement has no condition, or holds an error, or is read within itself past the
    /// bound.
    pub(super) fn in_refinement<T>(
        &mut self,
        refine: RefineId,
        value: Meant<'m, W>,
        with: impl FnOnce(&mut Self, TermRef<'m>) -> T,
    ) -> Result<T, Why> {
        let model = self.model;
        let stated_by = model.signed().shapes().refine_owner(refine);
        let condition = match model.bodies().open(refine) {
            Ok(Some(condition)) => condition,
            Ok(None) => return Err(Why::NoBody(stated_by)),
            Err(why) => return Err(Why::Error(why.clone())),
        };
        // A condition that comes back to itself nests as deep as the value does.
        if model.is_circular(refine) {
            self.past_frames(condition.root().at())?;
        }
        let rests = (self.rests_here(false), self.reaches);
        let mut head = self.head().under(Opens::Callee).resting(rests);
        let itself = condition.itself();
        if let Some(itself) = itself {
            // The type whose line states it may name type parameters, which its value's type fills.
            let value_ty = self.resolved(value.ty);
            let against = model
                .signed()
                .types()
                .ty(itself.ty())
                .laid_out_by()
                .and_then(|target| model.signed().spread_record_ty(value_ty, None, target))
                .unwrap_or(value_ty);
            let given = (model.signed().types()).stands_for(itself.ty(), against);
            head.types = given
                .into_iter()
                .map(|(param, ty)| (param, TypeIs::Ty(ty)))
                .collect();
        }
        let bound = itself.map(|id| (id, LocalBound::Value(value)));
        self.refining.push(refine);
        let given = self.framed(head, bound.into_iter().collect(), |s| {
            with(s, condition.root())
        });
        self.refining.pop();
        Ok(given)
    }

    /// That `value`, of `ty`, is one of `held`.
    pub(super) fn among(
        &mut self,
        value: &Meant<'m, W>,
        held: &[VariantId],
        ty: TyId,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut any = Vec::with_capacity(held.len());
        for variant in held {
            let is = self.is_variant(value.clone(), *variant, ty, w)?;
            any.push(is.into_truth(w)?);
        }
        Ok(truths::any(any, w))
    }

    /// That two values are one: of one type, an int and a ratio as one
    /// number, an optional as what it holds, a sum as its arm's value, a
    /// record as each field it shares.
    pub(super) fn equal(
        &mut self,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        self.equal_meaning(a, b, at, w)?.into_truth(w)
    }

    /// Whether `a` and `b`, two declared values that hold state, are one: each is the thing
    /// that its line declares, whatever its fields say. None for any other values.
    pub(super) fn one_held_thing(&self, a: &Meant<'m, W>, b: &Meant<'m, W>) -> Option<bool> {
        let (a_decl, b_decl) = (a.declared?, b.declared?);
        let holds = |of: &Meant<'m, W>| self.model.is_held_ty(self.resolved(of.ty));
        (holds(a) && holds(b)).then_some(a_decl == b_decl)
    }

    fn equal_meaning(
        &mut self,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (left, right) = (self.resolved(a.ty), self.resolved(b.ty));
        let truth_ty = self.truth_ty()?;
        if let Some(is_one) = self.one_held_thing(&a, &b) {
            return Ok(known_of(Value::Truth(is_one), truth_ty));
        }
        self.folded_truth(
            [a, b],
            truth_ty,
            |[x, y]| x.same(y, &Common::At(left)),
            |s, [a, b], w| {
                if s.one_sort(left, right)? {
                    let sort = s.sort_of(left, w)?;
                    let (a, b) = (s.value(a, w)?, s.value(b, w)?);
                    return Ok(w.equal(a, b, &sort));
                }
                let (source, target) = (s.shape(left)?, s.shape(right)?);
                // An int and a ratio are one number.
                if matches!(
                    (&*source, &*target),
                    (Shape::Int, Shape::Ratio) | (Shape::Ratio, Shape::Int)
                ) {
                    let wide = if matches!(&*source, Shape::Int) {
                        right
                    } else {
                        left
                    };
                    let sort = s.sort_of(wide, w)?;
                    let (a, b) = (s.fitted_to(a, wide, w)?, s.fitted_to(b, wide, w)?);
                    let (a, b) = (s.value(a, w)?, s.value(b, w)?);
                    return Ok(w.equal(a, b, &sort));
                }
                if let Some(holds) = s.across_sorts(&a, &b, at, w)? {
                    return Ok(holds);
                }
                if let Some(holds) = s.across_sorts(&b, &a, at, w)? {
                    return Ok(holds);
                }
                // A value of no optional is never `none`.
                let none = |shape: &Shape| matches!(shape, Shape::Opaque(OpaqueOf::None));
                if none(&source) || none(&target) {
                    return Ok(w.truth_of(false));
                }
                Err(Why::Fault(CheckerFault::UnexpectedForm))
            },
            w,
        )
    }

    /// That `a`, a value of a data type, is `b`, of another type, where
    /// they can be one, `none` being of the type of none.
    fn across_sorts(
        &mut self,
        a: &Meant<'m, W>,
        b: &Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let (ty, other) = (self.resolved(a.ty), self.resolved(b.ty));
        let shape = self.shape(ty)?;
        if shape.fields().is_some() {
            let Ok(others) = self.fields_of(other) else {
                return Ok(None);
            };
            let mine = self.fields_of(ty)?;
            if !mine.iter().all(|field| others.contains(field)) {
                return Ok(None);
            }
            let mut all = Vec::with_capacity(mine.len());
            for field in mine {
                let mine_read = self.read_field(a.clone(), field, ty, w)?;
                let other_read = self.read_field(b.clone(), field, other, w)?;
                all.push(self.equal(mine_read, other_read, at, w)?);
            }
            return Ok(Some(truths::all(all, w)));
        }
        let Shape::Data { of, .. } = &*shape else {
            return Ok(None);
        };
        match of {
            FamilyOf::Optional => {
                let present = self.optional_is(a.clone(), ty, w)?;
                if matches!(&*self.shape(other)?, Shape::Opaque(OpaqueOf::None)) {
                    let present = present.into_truth(w)?;
                    return Ok(Some(w.not(present)));
                }
                let same = self.guarded(
                    Logic::And,
                    present,
                    |s, w| {
                        let held = s.optional_part(a.clone(), ty, w)?;
                        s.equal(held, b.clone(), at, w)
                    },
                    w,
                )?;
                Ok(Some(same))
            }
            FamilyOf::Sum(_) => {
                let arms = self.sum_arms(ty)?;
                let mut any = Vec::new();
                for (nth, arm) in arms.iter().enumerate() {
                    if !self.meets_sort(*arm, other)? {
                        continue;
                    }
                    let is = self.sum_is(a.clone(), ty, nth, w)?;
                    let same = self.guarded(
                        Logic::And,
                        is,
                        |s, w| {
                            let there = s.sum_part(a.clone(), ty, nth, w)?;
                            s.equal(there, b.clone(), at, w)
                        },
                        w,
                    )?;
                    any.push(same);
                }
                Ok(Some(truths::any(any, w)))
            }
            FamilyOf::Tuple(arity) => {
                let Shape::Data {
                    of: FamilyOf::Tuple(other_arity),
                    ..
                } = &*self.shape(other)?
                else {
                    return Ok(None);
                };
                if arity != other_arity {
                    return Ok(None);
                }
                let mut all = Vec::with_capacity(*arity);
                for idx in 0..*arity {
                    let mine = self.read_tuple_index(a.clone(), idx, ty, w)?;
                    let theirs = self.read_tuple_index(b.clone(), idx, other, w)?;
                    all.push(self.equal(mine, theirs, at, w)?);
                }
                Ok(Some(truths::all(all, w)))
            }
            // Records and variants are handled above through `Shape::fields()`;
            // a carrying enum's value is no other sort's.
            FamilyOf::Record(_) | FamilyOf::Variant(_) | FamilyOf::Enum(_) => Ok(None),
        }
    }

    /// Whether values of the types `a` and `b` meet at one sort: they are
    /// of one, or both are numbers.
    fn meets_sort(&mut self, a: TyId, b: TyId) -> Result<bool, Why> {
        if self.one_sort(a, b)? {
            return Ok(true);
        }
        let (left, right) = (self.shape(a)?, self.shape(b)?);
        let number = |shape: &Shape| matches!(shape, Shape::Int | Shape::Ratio);
        Ok(number(&left) && number(&right))
    }

    /// What bounds an undecided `value`, of `ty`, at `at`: that it is a
    /// member of `of` where a domain is given, that `holds` holds of it
    /// where a condition is, and that it is a keyed extremum of `extreme`
    /// where a free `min`/`max` is.
    pub(super) fn bounded(
        &mut self,
        at: NodeRef,
        (value, ty): (Meant<'m, W>, TyId),
        limits: UndecidedBounds<'m>,
        w: &mut W,
    ) -> Vec<Truthful<'m, W>> {
        let mut said = Vec::new();
        if let Some(of) = limits.domain {
            said.push(self.member(value.clone(), of, &Common::At(ty), at, w));
        }
        if let Some(cond) = limits.holds {
            let it = [(
                cond.it,
                LocalBound::Value(value.clone().retyped(self.resolved(ty))),
            )];
            said.push(self.scoped(it, |s| s.truth_term(cond.holds, w)));
        }
        if let Some(binder) = limits.extreme {
            match self.bounded_extreme(at, (value, ty), binder, w) {
                Ok(each) => said.extend(each),
                Err(why) => said.push(Err(why)),
            }
        }
        said
    }

    /// That `value`, of `ty`, is one of the members of the keyed `min`/`max`
    /// `binder` that no taken member beats by its keys, or `none` when `ty`
    /// is optional and no member is taken.
    fn bounded_extreme(
        &mut self,
        at: NodeRef,
        (value, ty): (Meant<'m, W>, TyId),
        binder: TermRef<'m>,
        w: &mut W,
    ) -> Result<Vec<Truthful<'m, W>>, Why> {
        let Form::Binder(Binder::ByKeys {
            gives,
            over,
            vars,
            filter,
            keys,
        }) = binder.form()
        else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        let [var] = &vars[..] else {
            return Err(Why::Fault(CheckerFault::MalformedTerm));
        };
        let greatest = matches!(gives, Keyed::Greatest);
        let members = self.members_of(&over, w)?;
        let held = self.shape(ty)?.held();
        let elem_ty = held.unwrap_or(ty);
        let shape = (elem_ty, ty, held.is_some(), at);
        let (ranged, scope) = self.extreme_range(binder, &vars, *var, &members, at, w)?;
        let reached = ranged.some_one(w, |w, one| {
            self.in_member_truth(&scope, one, w, |s, w| {
                let taken = match filter {
                    Some(f) => s.truth_term(f, w)?,
                    None => w.truth_of(true),
                };
                let [member] = one else {
                    return Err(Why::Fault(CheckerFault::MalformedTerm));
                };
                let same = s.matches_extreme(&value, member.clone(), shape, w)?;
                Ok(truths::both(taken, &same, w))
            })
        });
        let first = ranged.every_pair(w, |w, pair| {
            let holds = (|| -> Truthful<'m, W> {
                let [one, other] = pair else {
                    return Err(Why::Fault(CheckerFault::MalformedTerm));
                };
                let (t1, k1) =
                    self.in_member_read(&scope, std::slice::from_ref(one), w, |s, w| {
                        s.keys_of((filter, &keys), w)
                    })?;
                let (t2, k2) =
                    self.in_member_read(&scope, std::slice::from_ref(other), w, |s, w| {
                        s.keys_of((filter, &keys), w)
                    })?;
                let same = self.matches_extreme(&value, one.clone(), shape, w)?;
                let ahead = self.keys_ahead(k1, k2, &keys, greatest, w)?;
                let mut premise = vec![same];
                premise.extend(t1);
                premise.extend(t2);
                Ok(truths::then(truths::all(premise, w), &ahead, w))
            })();
            self.truth_or_failed(holds, w)
        });
        if held.is_none() {
            return Ok(vec![Ok(reached), Ok(first)]);
        }
        let any = ranged.some_one(w, |w, one| {
            self.in_member_truth(&scope, one, w, |s, w| match filter {
                Some(f) => s.truth_term(f, w),
                None => Ok(w.truth_of(true)),
            })
        });
        let none_val = self.optional_made(None, ty, w)?;
        let is_none = self.equal(value, none_val, at, w)?;
        let absent = truths::then(w.not(any.clone()), &is_none, w);
        let present = truths::then(any, &reached, w);
        Ok(vec![Ok(absent), Ok(present), Ok(first)])
    }

    /// The domain over which [`Self::bounded_extreme`] quantifies: concrete
    /// values in evaluator domains (where `World::some`/`every` are absent),
    /// else a symbolic `World::Ranges`.
    fn extreme_range(
        &mut self,
        binder: TermRef<'m>,
        vars: &[LocalRef<'m>],
        var: LocalRef<'m>,
        members: &Members<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Result<ExtremeRange<'m, W>, Why> {
        if !w.reads_by_law() {
            match self.known_members(members, w) {
                Fold::Known((items, _)) => {
                    let var_ty = self.resolved(var.ty());
                    let mut values = Vec::with_capacity(items.len());
                    for item in items {
                        values.push(self.value(Meant::known(item, var_ty), w)?);
                    }
                    return Ok((ExtremeOver::Known(values), self.member_scope(binder, vars)));
                }
                Fold::Unfolded => {}
                Fold::Refused(why) => return Err(why),
            }
        }
        let (ranged, known) = self.ranging(members, true, at, w)?;
        Ok((
            ExtremeOver::Domain(ranged),
            self.member_scope(binder, vars).knowing(known),
        ))
    }

    /// That `value` equals `member` (wrapped as present when `optional`).
    fn matches_extreme(
        &mut self,
        value: &Meant<'m, W>,
        member: W::Value,
        (elem_ty, ty, optional, at): (TyId, TyId, bool, NodeRef),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let member = Meant::answer(member, elem_ty, w)?;
        let candidate = if optional {
            self.optional_made(Some(member), ty, w)?
        } else {
            member
        };
        self.equal(value.clone(), candidate, at, w)
    }

    /// Every value of the type `ty`, where the interpreter lists them: those of
    /// its ways that its refinements take.
    ///
    /// # Errors
    /// The interpreter lists no values of `ty`, for this reason.
    pub(super) fn values_of(&mut self, ty: TyId, w: &mut W) -> Result<BTreeSet<Value>, Why> {
        struct Collect<'s, 'w, 'm, W: World<'m>> {
            session: &'s mut Session<'m, W>,
            w: &'w mut W,
        }

        impl<'m, W: World<'m>> ListValues for Collect<'_, '_, 'm, W> {
            type Output = BTreeSet<Value>;
            type Error = Why;

            fn broken(&mut self, why: Reported) -> Why {
                Why::Error(why)
            }

            fn open(&mut self, ty: TyId) -> Why {
                Why::from(NoValue::Unread(ty))
            }

            fn whole(&mut self, plain: Plain) -> Result<BTreeSet<Value>, Why> {
                let layouts = self.session.model.signed().names().layouts();
                Ok(BTreeSet::from([Value::of_plain(plain, layouts)?]))
            }

            fn kind(
                &mut self,
                kinds: &[fair_names::language::NodeKind],
            ) -> Result<BTreeSet<Value>, Why> {
                let symbols = self.session.model.signed().names().symbols();
                let mut found = BTreeSet::new();
                for sym in symbols.design_ids() {
                    let holder = fair_names::symbols::Holder::Decl(sym);
                    if holder.kind().is_some_and(|k| kinds.contains(&k)) {
                        found.insert(Value::Node(holder));
                    }
                }
                for line in symbols.lines() {
                    let holder = fair_names::symbols::Holder::Line(line);
                    if holder.kind().is_some_and(|k| kinds.contains(&k)) {
                        found.insert(Value::Node(holder));
                    }
                }
                Ok(found)
            }

            fn combine(&mut self, parts: Vec<BTreeSet<Value>>) -> BTreeSet<Value> {
                parts.into_iter().flatten().collect()
            }

            fn refine(
                &mut self,
                ty: TyId,
                own: TyId,
                refines: &[RefineId],
                values: BTreeSet<Value>,
            ) -> Result<BTreeSet<Value>, Why> {
                self.session
                    .refined_values(values, (ty, own), refines, self.w)
            }
        }

        let signed = self.model.signed();
        signed.list_values(ty, &mut Collect { session: self, w })
    }

    /// Those of `values`, of the unrefined type `own`, that each of
    /// `refines`, the refinements of `ty` from the outermost, takes.
    ///
    /// # Errors
    /// Whether a refinement takes one of them is not known.
    pub(super) fn refined_values(
        &mut self,
        mut values: BTreeSet<Value>,
        (ty, own): (TyId, TyId),
        refines: &[RefineId],
        w: &mut W,
    ) -> Result<BTreeSet<Value>, Why> {
        let own = self.resolved(own);
        for refine in refines.iter().rev() {
            let mut kept = BTreeSet::new();
            for value in values {
                let said = self.refined(*refine, known_of(value.clone(), own), w)?;
                match said.known_truth()? {
                    Some(true) => {
                        kept.insert(value);
                    }
                    Some(false) => {}
                    None => return Err(Why::from(NoValue::Unread(ty))),
                }
            }
            values = kept;
        }
        Ok(values)
    }
}

/// Members quantified over by [`Session::bounded_extreme`]: concrete values in
/// evaluator domains or a symbolic `World::Ranges` otherwise.
type ExtremeRange<'m, W> = (
    ExtremeOver<<W as super::theory::Theory<'m>>::Value, <W as World<'m>>::Ranges>,
    MemberScope<'m, W>,
);

enum ExtremeOver<V, R> {
    Known(Vec<V>),
    Domain(R),
}

impl<V: Clone, R: Clone> ExtremeOver<V, R> {
    fn some_one<'m, W: World<'m, Value = V, Ranges = R>>(
        &self,
        w: &mut W,
        mut holds: impl FnMut(&mut W, &[V]) -> W::Truth,
    ) -> W::Truth {
        match self {
            ExtremeOver::Known(values) => {
                let each = values
                    .iter()
                    .map(|one| holds(w, std::slice::from_ref(one)))
                    .collect();
                truths::any(each, w)
            }
            ExtremeOver::Domain(ranged) => w.some(ranged.clone(), 1, &mut holds),
        }
    }

    fn every_pair<'m, W: World<'m, Value = V, Ranges = R>>(
        &self,
        w: &mut W,
        mut holds: impl FnMut(&mut W, &[V]) -> W::Truth,
    ) -> W::Truth {
        match self {
            ExtremeOver::Known(values) => {
                let mut each = Vec::with_capacity(values.len().saturating_mul(values.len()));
                for one in values {
                    for other in values {
                        each.push(holds(w, &[one.clone(), other.clone()]));
                    }
                }
                truths::all(each, w)
            }
            ExtremeOver::Domain(ranged) => w.every(ranged.clone(), 2, &mut holds),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fair_sema::model::declared::kind;
    use fair_value::NoValue;

    use crate::eval::{DesignStated, Evaluator};
    use crate::interp::handles::Why;
    use crate::interp::interpreted::Interpreted;
    use crate::interp::session::Interpreting;

    #[test]
    fn empty_match_asks_the_domain_like_first_holding() {
        let read = fair_deliver::fixture::design(&[("a/x.fair", "# fair\nconst n: int = 1\n")]);
        let within = Interpreted::for_test(Arc::clone(read.model()));
        let constant = within
            .model()
            .declared_by_design::<kind::Const>()
            .next()
            .expect("the const is declared");
        let term = constant.sound().expect("the const has a body").root();
        let ty = term.ty();

        let mut session = Interpreting::evaluating(&within);
        let mut domain = Evaluator::new(DesignStated);
        let from_match = session.matched(term, &[], &[], &mut domain);
        let from_choice = session.first_holding(ty, false, |_, _| None, &mut domain);

        assert_eq!(
            from_match.map(|_| ()).map_err(Why::no_value),
            Err(NoValue::Unread(ty))
        );
        assert_eq!(
            from_choice.map(|_| ()).map_err(Why::no_value),
            Err(NoValue::Unread(ty))
        );
    }
}
