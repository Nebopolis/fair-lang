//! Binders, patterns, coercions, membership and the type-shaped reads of
//! a value: what holds of each member of a domain, what a pattern takes,
//! a value read as another type, the fields and arms of data, and what a
//! type asks of a value.

use std::sync::Arc;

use fair_base::Decimal;
use fair_lang_base::{Rational, Reported};
use fair_syntax::NodeRef;

use crate::env::Binds;
use fair_names::symbols::{
    ConstId, FieldId, Group as _, Holder, OfHolder as _, RecordId, Sym, UnitId, ValueId, VariantId,
};
use fair_terms::{
    Arm, Binder, Binding, Cond, Constructed, Domain, ExpandDomain, Form, KnownDomain, LocalRef,
    Logic, MemberIn, Operation, Pat, PatNum, PatRef, TermRef, Test, Viewed, Written, expand_domain,
};
use fair_types::asks::RefineId;
use fair_types::fit::{Coercion, Wrap, coercion};
use fair_types::kind::{ArmPattern, TyId};
use fair_types::ways::{ListValues, Plain};
use fair_value::{
    CheckerFault, Common, EvalValue, ExtremeOrder, Interim, KeyOrder, NoValue, Value, counted,
    extreme, first_by, imaged, summed,
};

use super::atom::Atom;
use super::case::Seen;
use super::compared::{Compares, ReadOver};
use super::fold::{Case, Fold, all_known};
use super::forms::known_of;
use super::handles::{
    ArmOf, CallAt, Calling, CallingOf, Given, GivenOf, OpaqueOf, PartOf, Token, Why,
};
use super::parts::unread;
use super::picks::{Picks, PicksOf};
use super::precondition::names_calls;
use super::session::{
    BoundLocals, CallReading, Framing, Interpreting, Keeps, LocalBound, LongRanges, Meaning, Meant,
    Opening, Opens, ReadAt, Repr, Standing, Truthful,
};
use super::sorts::{FamilyOf, Shape};
use super::theory::World;
use super::truths::{self, join_truths};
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
        todo!()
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
        todo!()
    }

    /// The place of each of `members` among those the domain was handed,
    /// the first where two are one: none where it was handed none of them.
    fn places(&self, members: &[W::Value]) -> Option<Box<[usize]>> {
        todo!()
    }

    /// The member `member` of type `ty`, as the meaning it was written
    /// from where every item handed as it knows the same structure,
    /// else as the domain's answer.
    fn meant(&self, member: &W::Value, ty: TyId, w: &W) -> Meaning<'m, W> {
        todo!()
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
    todo!()
}

/// The place among `vars` of the variable whose field `t` reads, the
/// field, and the term it is read of, where `t` is `v.f`.
fn field_of_var<'m>(
    t: TermRef<'m>,
    vars: &[LocalRef<'m>],
) -> Option<(usize, FieldId, TermRef<'m>)> {
    todo!()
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
        todo!()
    }
}

/// The values a variable of a `∀` or a `∃` over every value of a type was
/// given, none of which settles it alone.
#[derive(Default)]
struct Tried {
    at: Vec<EvalValue>,
    /// What its terms then had for values.
    seen: Seen,
    /// Those it had no answer at, with why.
    failed: Vec<(EvalValue, Why)>,
}

impl Tried {
    /// Those of `ty` its terms had for values that it was not given.
    fn met(&self, case: &super::case::Case<'_>, ty: TyId) -> Vec<EvalValue> {
        todo!()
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
        todo!()
    }

    /// Its conjuncts.
    fn conjuncts(self) -> Vec<TermRef<'m>> {
        todo!()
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
        todo!()
    }

    /// The member at the place `nth`.
    fn get(&self, nth: usize) -> Option<Interim> {
        todo!()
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
        todo!()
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
    todo!()
}

/// What a binder kept of each member it read, with the value of the
/// member, what a `∀` or a `∃` joined, and the order of its keys.
type KeptReads<'a> = (
    Vec<(Option<Value>, Vec<Value>)>,
    Result<bool, NoValue>,
    &'a [KeyOrder],
);

fn key_order(desc: bool) -> KeyOrder {
    todo!()
}

fn extreme_order(greatest: bool) -> ExtremeOrder {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The binder `binder` of the term `t`: every, some, count, each,
    /// least, greatest, and the keyed extremes.
    pub(super) fn binder(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
    }

    /// What a binder ranges over, `over`: members written out, or the
    /// term, the type or the ends it names, read.
    fn members_of(&mut self, over: &Domain<Viewed<'m>>, w: &mut W) -> Result<Members<'m, W>, Why> {
        todo!()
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
        todo!()
    }

    /// The type of the members of the set or list type `ty`.
    pub(super) fn element_of(&mut self, ty: TyId) -> Result<TyId, Why> {
        todo!()
    }

    /// The members of `members` that the interpreter knows, each a known value, with
    /// the type of a member: the values of a type that evaluation lists,
    /// the members of a known collection, the ints between known
    /// ends that are few, and the known members written out. Refused where
    /// listing fails.
    fn known_members(&mut self, members: &Members<'m, W>, w: &mut W) -> Fold<(Vec<Interim>, TyId)> {
        todo!()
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
        todo!()
    }

    /// The ints from `low` to `high`, however many, where the range is of ints
    /// and both are known.
    fn known_ints(&self, low: &Meant<'m, W>, high: &Meant<'m, W>) -> Option<Pool> {
        todo!()
    }

    /// Hands `items` of type `ty` to the domain as known items.
    fn known_ranges(
        &mut self,
        items: Vec<Interim>,
        ty: TyId,
        w: &mut W,
    ) -> Result<(W::Ranges, Handed<'m, W>), Why> {
        todo!()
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
        todo!()
    }

    /// The members of the collection `of`, as the domain reads them.
    pub(super) fn over_whole(&mut self, of: &Meant<'m, W>, w: &mut W) -> Result<W::Ranges, Why> {
        todo!()
    }

    /// The values of `ty`, each of which meets the type.
    pub(super) fn over_values(
        &mut self,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Ranges, Why> {
        todo!()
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
        todo!()
    }

    /// The scope of a body read of the members of `vars`, which `t` binds.
    fn member_scope(&self, t: TermRef<'m>, vars: &[LocalRef<'m>]) -> MemberScope<'m, W> {
        todo!()
    }

    /// The scope of a body that binds no local, read at `at`.
    pub(super) fn plain_scope(&self, at: NodeRef) -> MemberScope<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// What the body of a binder says of the member bound: its truth,
    /// where the filter takes the member as `every` says.
    fn member_holds(
        &mut self,
        (filter, body): (Option<TermRef<'m>>, TermRef<'m>),
        every: bool,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }

    /// What a quantifier's body says of one member where a filter reads
    /// it: under `every`, a member the filter rejects holds vacuously;
    /// under `some`, the member is taken and holds.
    fn vacuously(every: bool, filter: Option<W::Truth>, holds: W::Truth, w: &mut W) -> W::Truth {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// `each x ∈ c · v`: the collection of the values `v` takes at the
    /// members the filter takes. Over a list with no filter, it is the
    /// list of the values at each place.
    fn imaged(
        &mut self,
        t: TermRef<'m>,
        (vars, filter, body): (&[LocalRef<'m>], Option<TermRef<'m>>, TermRef<'m>),
        members: &Members<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
    }

    /// Whether the member bound is taken, and the value of `body` of it.
    fn image_of(
        &mut self,
        (filter, body): (Option<TermRef<'m>>, TermRef<'m>),
        w: &mut W,
    ) -> (Option<W::Truth>, W::Value) {
        todo!()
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
        todo!()
    }

    /// Whether the member bound is taken, and the value of each key of
    /// the order of it.
    fn keys_of(
        &mut self,
        (filter, keys): (Option<TermRef<'m>>, &[(TermRef<'m>, bool)]),
        w: &mut W,
    ) -> KeyedMember<W::Truth, W::Value> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Whether the filter and the body of `of` only compare the value of each
    /// of `vars`.
    fn only_compares(
        &self,
        case: &super::case::Case<'m>,
        of: &OfEvery<'_, 'm>,
        vars: &[LocalRef<'m>],
    ) -> bool {
        todo!()
    }

    /// Whether the filter of `of` rules out the values `bound` of its
    /// variables, which then settle nothing, or else its body holds of them.
    fn at_members(
        &mut self,
        of: &OfEvery<'_, 'm>,
        bound: &[(LocalRef<'m>, EvalValue)],
        w: &mut W,
    ) -> Result<bool, Why> {
        todo!()
    }

    /// Notes for the case what a binder of `quant` reads inside of what it
    /// `kept` of each member.
    ///
    /// # Errors
    /// A read has no value.
    fn reads_kept(
        &self,
        quant: Binding,
        kept: &[(Option<Value>, Vec<Value>)],
    ) -> Result<(), NoValue> {
        todo!()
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
        todo!()
    }

    fn record_binder_witnesses(
        &mut self,
        collection_atom: Option<&Atom>,
        vars: &[LocalRef<'m>],
        tuple: &[usize],
        known: &Pool,
    ) {
        todo!()
    }

    /// Each variable of `plan` bound to its known member at its place among
    /// `places`: none where a place has no member.
    fn bound_at(&self, plan: &Plan<'_, 'm>, places: &[usize]) -> Option<BoundLocals<'m, W>> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The place among `vars` of the last variable `t` reads, 0 where it
    /// reads none: none where another local it reads does not stand around
    /// the binder, or it binds a local for the terms beside it.
    fn place_read(&self, t: TermRef<'m>, vars: &[LocalRef<'m>]) -> Option<usize> {
        todo!()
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
        todo!()
    }

    /// The value of `t`, read as a member's body reads it, where it is
    /// known whole and holds no template with a hole.
    fn plain_value(&mut self, t: TermRef<'m>, w: &mut W) -> Option<EvalValue> {
        todo!()
    }

    /// The picks of `field` over `members`, each read as the binder's
    /// variable `var` is and its field read at the type of `of`, as the
    /// binder's own read `var.field` reads it.
    fn picks_of(
        &mut self,
        members: &Arc<[Value]>,
        (var, of): (LocalRef<'m>, TermRef<'m>),
        field: FieldId,
        w: &mut W,
    ) -> Arc<Picks> {
        todo!()
    }

    /// What the reads `reads` of a binder give of the tuple bound, where
    /// the filter takes it and each is a known value or has none: a
    /// filter with no value fails each read.
    fn tuple_read(
        &mut self,
        (filter, reads): (Option<Read<'m, '_>>, &[Read<'m, '_>]),
        w: &mut W,
    ) -> Tuple {
        todo!()
    }

    /// What `read` means of the tuple bound: a term's meaning, and a
    /// conjunction left joined as `∧` joins it.
    fn read_of(&mut self, read: Read<'m, '_>, w: &mut W) -> Meaning<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
    }

    pub(super) fn matched_with(
        &mut self,
        subject_terms: &[TermRef<'m>],
        arms: &[Arm<Viewed<'m>>],
        ty: TyId,
        mut eval_body: impl FnMut(&mut Self, TermRef<'m>, &mut W) -> Meaning<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// One case of a `match`: the test that takes it, and its value.
    fn case_of_arm(
        &mut self,
        subjects: &[(TermRef<'m>, Meant<'m, W>)],
        arm: &Arm<Viewed<'m>>,
        eval_body: &mut impl FnMut(&mut Self, TermRef<'m>, &mut W) -> Meaning<'m, W>,
        w: &mut W,
    ) -> Result<Case<'m, W>, Why> {
        todo!()
    }

    /// A value read as a value of another type, the term `t`.
    pub(super) fn coerce(
        &mut self,
        t: TermRef<'m>,
        how: &Coercion,
        of: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The name of a record's declared value read as that value: the value
    /// it declares, or the one value of its type the name stands for.
    fn name_read(
        &mut self,
        t: TermRef<'m>,
        (of, named): (TermRef<'m>, Meant<'m, W>),
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// `part`, one value a record or a variant carries, fitted to the type `to`.
    fn part_widened(
        &mut self,
        part: Meant<'m, W>,
        to: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The map of `to` of the keys of `value`, each as `key` reads it, and
    /// what it holds at each, as `held` reads it: a map made of the same
    /// keys, each holding its value so read.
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
        todo!()
    }

    /// The keys of the map `map`, whose keys are of the type `key`, as a
    /// set, with its sort.
    pub(super) fn map_keys(
        &mut self,
        map: W::Value,
        key: TyId,
        w: &mut W,
    ) -> Result<(W::Value, W::Sort), Why> {
        todo!()
    }

    /// The value the map `map` holds at the key `key`, of the type `held`.
    pub(super) fn map_get(
        &mut self,
        map: W::Value,
        key: W::Value,
        held: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// A value of an enum, read as the node of the variant it is.
    fn coerced_variant(
        &mut self,
        value: Meant<'m, W>,
        (from, to): (TyId, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `meant`, read as a value of `to`: an int where a ratio is asked is
    /// the ratio, and any other is as it is.
    pub(super) fn fitted_to(&mut self, meant: Meant<'m, W>, to: TyId, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// `meant` read as a value of `ty` where `ty` is of its own type's
    /// sort, and kept at its own type otherwise.
    pub(super) fn read_at(&mut self, meant: Meant<'m, W>, ty: TyId) -> Meaning<'m, W> {
        todo!()
    }

    /// Whether values of the types `a` and `b` are of one sort, held there
    /// alike: of one shape, and of one family and arguments where it is
    /// data.
    pub(super) fn one_sort(&mut self, a: TyId, b: TyId) -> Result<bool, Why> {
        todo!()
    }

    /// Whether each arm of a sum of `a` stands where the arm of one sort
    /// with it stands in a sum of `b`: two arms of one sort, as a text and a
    /// path are, are told apart by their place alone.
    fn arms_alike(&self, a: &[TyId], b: &[TyId]) -> bool {
        todo!()
    }

    /// Whether two data shapes' type-argument lists are of one sort
    /// pairwise. A variant's own type gives none, as an enum that takes none does.
    fn same_data_args(&mut self, a1: Option<&[TyId]>, a2: Option<&[TyId]>) -> Result<bool, Why> {
        todo!()
    }

    /// The negation of a truth `value`, preserving a known boolean across domains.
    pub(super) fn negate_truth(value: Meant<'m, W>, truth_ty: TyId, w: &mut W) -> Meaning<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// That the written value `written` is `subject`.
    fn takes_lit(
        &mut self,
        on: Against,
        subject: Meant<'m, W>,
        written: &Written<Viewed<'m>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The number a pattern writes, of the type `ty` of its subject.
    fn pattern_number(
        &mut self,
        negative: bool,
        value: Decimal,
        unit: Option<UnitId>,
        ty: TyId,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    fn list_nth_meaning(
        &mut self,
        subject: &Meant<'m, W>,
        nth: usize,
        element: TyId,
        element_ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    fn list_tail_meaning(
        &mut self,
        subject: &Meant<'m, W>,
        skip: usize,
        list_raw_ty: TyId,
        list_ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The element of the list `list` at `place`, where the list has one.
    fn list_element(
        &mut self,
        list: W::Value,
        place: W::Value,
        element: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// That each pattern in `cases` takes its paired subject, leaving bindings in scope.
    pub(super) fn take_all(
        &mut self,
        cases: &[(TermRef<'m>, PatRef<'m>)],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    fn number_order_meaning(
        &mut self,
        strict: bool,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The refinement `refine` of `value`, as the design states it.
    pub(super) fn refinement(
        &mut self,
        refine: RefineId,
        value: Meant<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// What the refinement `refine` says of `value`, as the design states it.
    pub(super) fn refined(
        &mut self,
        refine: RefineId,
        value: Meant<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That `value`, of `ty`, is one of `held`.
    pub(super) fn among(
        &mut self,
        value: &Meant<'m, W>,
        held: &[VariantId],
        ty: TyId,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That no two members of the collection `value`, of `ty`, share the
    /// value of a field their record marks `via unique`: none where its
    /// members are of no such record.
    pub(super) fn unique_in(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Option<Truthful<'m, W>> {
        todo!()
    }

    /// That each member of the collection `value` is the one member with
    /// its value of each of `fields`.
    fn each_unique(
        &mut self,
        value: Meant<'m, W>,
        (ty, element): (TyId, TyId),
        fields: &[FieldId],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That the member `members` of a set is the member its value of each
    /// of `fields` picks.
    fn unique_member(
        &mut self,
        members: &[W::Value],
        element: TyId,
        fields: &[FieldId],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Whether no two members of a collection share the value of `field`.
    pub(crate) fn is_unique(&self, field: FieldId) -> bool {
        todo!()
    }

    /// The fields of the record `element` marks `via unique`, where it is
    /// a record with some.
    pub(super) fn unique_fields(&mut self, element: TyId) -> Option<Vec<FieldId>> {
        todo!()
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
        todo!()
    }

    fn equal_meaning(
        &mut self,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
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
        todo!()
    }

    /// Whether values of the types `a` and `b` meet at one sort: they are
    /// of one, or both are numbers.
    fn meets_sort(&mut self, a: TyId, b: TyId) -> Result<bool, Why> {
        todo!()
    }

    /// What bounds an undecided `value`, of `ty`, at `at`: that it is a
    /// member of `of` where a domain is given, and that `holds` holds of
    /// it where a condition is.
    pub(super) fn bounded(
        &mut self,
        at: NodeRef,
        (value, ty): (Meant<'m, W>, TyId),
        (of, holds): (Option<Domain<Viewed<'m>>>, Option<Cond<Viewed<'m>>>),
        w: &mut W,
    ) -> Vec<Truthful<'m, W>> {
        todo!()
    }

    /// Every value of the type `ty`, where the interpreter lists them: its ways, the
    /// values declared of a std record, and those its refinements take.
    ///
    /// # Errors
    /// The interpreter lists no values of `ty`, for this reason.
    pub(super) fn values_of(&mut self, ty: TyId, w: &mut W) -> Result<Vec<Interim>, Why> {
        todo!()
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
        todo!()
    }
}
