//! What the solver's domain answers of the run and the design: fresh
//! values for what the interpreter's entities stand for, givens with their source,
//! reads the design leaves open, calls inlined or read by contract, and
//! binders and laws, each body in a scope of its own.

use std::rc::Rc;

use fair_interp::interp::handles::{CallAt, Calling, Entity, Given, ReadOpen};
use fair_interp::interp::theory::{Theory, World};
use fair_solve::{
    AnySort, BoolS, Collection, Data, Engine, FnSym, IntS, SeqS, SetFiltered, SetS,
    Sort as SolverSort, Sorted, Stated, Sx, Term, Unfolds,
};

use super::natives::{Callee, Func, Function, Native};
use super::{Fault, Lowered, NoTerm, Pass, Scope, SolverKey, Solving, Sort, Source, Truth, Value};

/// What a binder ranges over: members written out one by one, the members
/// of a set, or the places of a list, which a count counts.
#[derive(Clone, Debug)]
pub(crate) enum Ranging<'m, 's> {
    /// Each member, written out.
    Items(Vec<Lowered<'m, 's>>),
    /// The members of a set, each of the sort `of`.
    Members { set: Sx<'s, SetS>, of: Sort<'m, 's> },
    /// The members of a list, each of the sort `of`, counted by place.
    Places {
        list: Sx<'s, SeqS>,
        of: Sort<'m, 's>,
    },
}

/// What a law's body gives: its truth, and its triggers.
type Laid<'m, 's> = (Truth<'m, 's>, Vec<Vec<Value<'m, 's>>>);

/// What a binder ranges over, or why it has no meaning.
pub(crate) type Ranges<'m, 's> = Result<Ranging<'m, 's>, NoTerm<'m>>;

/// A binder's members as one set the solver binds a variable over.
struct Ranged<'m, 's> {
    /// The members, or the places of `list` where a count counts them.
    set: Sx<'s, SetS>,
    /// The sort of a member.
    of: Sort<'m, 's>,
    /// The list the members are of, where they are of one.
    list: Option<Sx<'s, SeqS>>,
    /// Whether `set` holds the places of `list`, so a member is the
    /// element at its place.
    by_place: bool,
}

/// What a binder body says of one member, which its filter takes: the
/// filter, or none where every member counts, and the value it gives.
type Taken<'m, 's> = (Option<Truth<'m, 's>>, Value<'m, 's>);

/// What a filtered list's image reads at a place of its source, each a
/// function of the members around and the place, so the body is read once
/// at a place however many laws read it there.
struct Picks<'m, 's> {
    /// Whether the filter takes the element at the place.
    taken: FnSym<'s>,
    /// What the body gives of the element at the place.
    gives: FnSym<'s>,
    /// The members around the image, which each function reads first.
    around: Vec<Term<'s>>,
    /// The sort of what the body gives.
    element: Sort<'m, 's>,
}

/// Accumulator for guarded tuple expansion over a finite superset.
struct GuardedTuples<'m, 's> {
    bound: Vec<Value<'m, 's>>,
    guards: Vec<Sx<'s, BoolS>>,
    out: Vec<Sx<'s, BoolS>>,
}

/// The data sort of a tuple of values of one sort, and the function that
/// reads the value at each place of it.
pub(super) type TupleSort<'s> = (AnySort<'s>, Rc<[FnSym<'s>]>);

/// What a binder's finite superset lookup is bounded to.
const MAX_SUPERSET: usize = 16;

/// The most tuples a count over a collection of few members is stated to be
/// within.
const FEW_TUPLES: i128 = 16;

/// The most members of a range of an end not known whose tuples a count over
/// several variables gives the solver one by one.
const FEW_MEMBERS: i128 = 16;

/// The most tuples a count over several variables gives the solver one by
/// one: the pairs of the longest range a binder writes out.
const MOST_TUPLES: usize = 64 * 64;

impl<'m, 's> Solving<'m, '_, 's> {
    /// That `body` holds of every member of `set`, built once with the
    /// member bound, in a scope of its own: what the body was given holds of
    /// every member too, and is given around. A body whose scope lost a
    /// given has no meaning, since without it the binder says more than the
    /// design.
    pub(super) fn binding(
        &mut self,
        set: Sx<'s, SetS>,
        of: SolverSort<'s>,
        body: impl FnOnce(&mut Self, Term<'s>) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// The places of `list`: the ints from 0 to its length less one.
    pub(super) fn places(&mut self, list: Sx<'s, SeqS>) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        todo!()
    }

    /// What `over` ranges over as one set, none where it writes no member.
    fn ranged(
        &mut self,
        over: Ranging<'m, 's>,
        by_place: bool,
    ) -> Result<Option<Ranged<'m, 's>>, NoTerm<'m>> {
        todo!()
    }

    /// The value a member of `ranged` stands for: the member, or the element
    /// of its list at the member where it is a place.
    fn member_value(&mut self, ranged: &Ranged<'m, 's>, member: Term<'s>) -> Value<'m, 's> {
        todo!()
    }

    /// That `per` holds of every member of `ranged`.
    fn each_member(
        &mut self,
        ranged: &Ranged<'m, 's>,
        per: impl FnOnce(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// The solver's sort of the variable a binder over `ranged` binds.
    fn bound_sort(&mut self, ranged: &Ranged<'m, 's>) -> Result<SolverSort<'s>, NoTerm<'m>> {
        todo!()
    }

    /// That `per` holds of some member of `ranged`.
    fn some_member(
        &mut self,
        ranged: &Ranged<'m, 's>,
        per: impl FnOnce(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// That a member is taken: its filter, or true where there is none.
    fn taken(&mut self, filter: Option<Truth<'m, 's>>) -> Truth<'m, 's> {
        todo!()
    }

    /// What `body` holds of each tuple of `vars` members written out.
    ///
    /// # Errors
    /// The body of a tuple has no truth: the first such, and no tuple
    /// after it is read.
    fn tuples(
        &mut self,
        items: &[Lowered<'m, 's>],
        vars: usize,
        bound: &mut Vec<Value<'m, 's>>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        out: &mut Vec<Sx<'s, BoolS>>,
    ) -> Result<(), NoTerm<'m>> {
        todo!()
    }

    /// What `body` holds of each tuple of `vars` candidate members of `set`,
    /// each tuple guarded by every element's membership in `set`.
    fn tuples_in(
        &mut self,
        (set, items, vars): (Sx<'s, SetS>, &[Lowered<'m, 's>], usize),
        acc: &mut GuardedTuples<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        todo!()
    }

    /// Recorded finite candidate superset for `set` if its case guard holds here.
    pub(super) fn superset_of(&self, set: Sx<'s, SetS>) -> Option<Vec<Term<'s>>> {
        todo!()
    }

    /// Finite candidate superset for `set`, from either a literal set or recorded superset.
    fn finite_superset(&self, set: Sx<'s, SetS>) -> Option<Vec<Term<'s>>> {
        todo!()
    }

    /// Records a bounded finite superset for a ground set term `out`.
    fn record_superset(&mut self, out: Sx<'s, SetS>, cands: Vec<Term<'s>>) {
        todo!()
    }

    /// Propagates finite supersets across set union `out = a ∪ b`.
    pub(super) fn record_superset_union(
        &mut self,
        out: Sx<'s, SetS>,
        a: Sx<'s, SetS>,
        b: Sx<'s, SetS>,
    ) {
        todo!()
    }

    /// Propagates finite supersets across set intersection `out = a ∩ b`.
    pub(super) fn record_superset_inter(
        &mut self,
        out: Sx<'s, SetS>,
        a: Sx<'s, SetS>,
        b: Sx<'s, SetS>,
    ) {
        todo!()
    }

    /// Propagates a finite superset from `src` to a subset `out` (such as `src \ b`).
    pub(super) fn record_superset_from(&mut self, out: Sx<'s, SetS>, src: Sx<'s, SetS>) {
        todo!()
    }

    /// Propagates finite supersets across a covering `ite` chain of sets.
    pub(super) fn record_superset_choose(
        &mut self,
        out: Sx<'s, SetS>,
        branches: &[(Sx<'s, BoolS>, Lowered<'m, 's>)],
    ) {
        todo!()
    }

    /// That `body` holds of every tuple of `vars` members of `ranged`, each
    /// variable bound over it in turn. A member is a place where `ranged` is
    /// of places, and [`Self::member_value`] gives the value it stands for.
    fn quantified(
        &mut self,
        ranged: &Ranged<'m, 's>,
        vars: usize,
        bound: &mut Vec<Term<'s>>,
        body: &mut dyn FnMut(&mut Self, &[Term<'s>]) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// The collection `sort` with no member, as what a binder over no
    /// member gives.
    fn emptied(&mut self, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    /// That the list `to` holds the image of `from` through `body`, which
    /// gives an `element`: place by place where the body has no filter.
    /// Where it has one, the body is read once, at each place of `from`, into
    /// whether the place is taken and what it gives, and `to` holds what the
    /// taken places give, in their order, and those alone.
    fn list_image(
        &mut self,
        (from, to): (Sx<'s, SeqS>, Sx<'s, SeqS>),
        (of, element): (&Sort<'m, 's>, &Sort<'m, 's>),
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        todo!()
    }

    /// What a filtered image of `element`s reads at each place of its
    /// source, each a function of its own of the members around and the
    /// place.
    fn picks(&mut self, element: &Sort<'m, 's>) -> Result<Picks<'m, 's>, NoTerm<'m>> {
        todo!()
    }

    /// Whether `picks` takes the element at `place`, and what it gives.
    fn picked(
        &mut self,
        picks: &Picks<'m, 's>,
        place: Sx<'s, IntS>,
    ) -> Result<(Sx<'s, BoolS>, Lowered<'m, 's>), NoTerm<'m>> {
        todo!()
    }

    /// Emits the strictly increasing index map from filtered list `to` back into
    /// the places of its source that `picks` takes, triggered on `to[k]` so
    /// symbolic indices instantiate without enumerating concrete positions.
    fn filtered_pos_laws(
        &mut self,
        to: Sx<'s, SeqS>,
        (old, new, places): (Sx<'s, IntS>, Sx<'s, IntS>, Sx<'s, SetS>),
        picks: &Picks<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        todo!()
    }

    /// Exact list comprehension over a literal sequence's items without
    /// quantified sequence laws.
    fn list_image_items(
        &mut self,
        items: Vec<Term<'s>>,
        seq: fair_solve::SeqSort<'s>,
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Exact linear sum over a literal sequence's items without set deduplication.
    fn list_sum_items(
        &mut self,
        items: Vec<Term<'s>>,
        of: &Sort<'m, 's>,
        zero: &Lowered<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Congruent, additive symbolic sum over a list: maps `list` through `body`
    /// (reusing `list` directly for identity sums), applies the canonical
    /// `list_sum` function, and states empty, singleton, non-negativity, and
    /// `++` additivity axioms.
    fn list_sum(
        &mut self,
        (list, of): (Sx<'s, SeqS>, Sort<'m, 's>),
        zero: &Lowered<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Exact indicator sum over a finite set of known items, deduplicating equal members.
    fn count_set_items(
        &mut self,
        items: &[Lowered<'m, 's>],
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Exact indicator sum over a literal list's items without set deduplication.
    fn count_list_items(
        &mut self,
        items: &[Term<'s>],
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Whether `self.give(Source::Built, ...)` writes unconditionally into `self.goal`
    /// without case guards, held-body deferral, binder scoping, or nested-ask deferral.
    const fn is_top_level(&self) -> bool {
        todo!()
    }

    /// Congruent, algebraic symbolic count over a list via `Engine::seq_count`.
    fn count_list(
        &mut self,
        list: Sx<'s, SeqS>,
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The members of `set`, each of the sort `of`, that `body` holds of,
    /// as `Engine::set_filter` builds them, with the body in a scope of its
    /// own.
    fn filtered(
        &mut self,
        set: Sx<'s, SetS>,
        of: SolverSort<'s>,
        body: impl FnOnce(&mut Self, Term<'s>) -> Truth<'m, 's>,
    ) -> Result<SetFiltered<'s, ()>, NoTerm<'m>> {
        todo!()
    }

    /// Congruent symbolic count over a set via `Engine::set_filter`.
    fn count_set(
        &mut self,
        set: Sx<'s, SetS>,
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Filtered-set count of the members of one variable, or of the places
    /// of a list, for a count inside a binder.
    fn count_fallback(
        &mut self,
        over: Ranging<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The count of the tuples of `vars` members `body` holds of, two or
    /// more. Over members written out, it is the total over the first member
    /// of the count of the rest. Else it is the size of the set of those
    /// tuples, each of members, or of places of a list.
    fn count_tuples(
        &mut self,
        over: Ranging<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// A count of more tuples than the solver is given one by one, over a
    /// collection of at most `size` members, or of that many where `exact`:
    /// a number between 0 and the count of all tuples, 0 where `body` holds
    /// of none and that count where it holds of all. Evaluation computes the
    /// count a model gives, so no goal is decided by any other value of it.
    fn count_many(
        &mut self,
        over: Ranging<'m, 's>,
        (vars, size, exact): (usize, usize, bool),
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The data sort of a tuple of `vars` values of `member`, with the
    /// function that reads each: one for all counts of such tuples.
    fn tuple_sort(
        &mut self,
        member: SolverSort<'s>,
        vars: usize,
    ) -> Result<TupleSort<'s>, NoTerm<'m>> {
        todo!()
    }

    /// The set that stands for the tuples of `vars` members of `ranged` that
    /// `body` holds of, each a value of `tuple`, with nothing yet stated of
    /// it. Outside a binder it is a function of the collection for each
    /// body, so two equal collections give one set.
    fn tuples_counted(
        &mut self,
        ranged: &Ranged<'m, 's>,
        vars: usize,
        tuple: AnySort<'s>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        todo!()
    }

    /// Exact set comprehension over a finite list of known items using flat
    /// per-candidate membership biconditionals and a single finite-superset
    /// bound instead of nested `ite`/`union` chains. When `guard_set` is
    /// `Some(src)`, each item is only taken if it belongs to `src`.
    fn set_image_items(
        &mut self,
        (items, guard_set): (&[Lowered<'m, 's>], Option<Sx<'s, SetS>>),
        set_sort: fair_solve::SetSort<'s>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// That `image` is exactly the values `body` gives of the members of
    /// `ranged` its filter takes.
    fn set_image(
        &mut self,
        ranged: &Ranged<'m, 's>,
        (image, element): (Sx<'s, SetS>, SolverSort<'s>),
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        todo!()
    }

    /// Evaluates `read` without the enclosing case-branch path, while staying
    /// in the current binder and held-call scope.
    fn uncased<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    /// The truth `stated` says of a law: its body, with what the body was
    /// given, and its triggers, unfolded as `unfolds` says.
    fn stated(
        &mut self,
        (params, vars): (&[Sort<'m, 's>], &[Sort<'m, 's>]),
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Laid<'m, 's>,
        unfolds: Unfolds,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// The law over `sorts` that `body` states, built in a scope of its own
    /// with the law's variables the members it binds: what the body was
    /// given holds inside the law, beside what it states.
    fn scoped_law(
        &mut self,
        (params, unfolds, sorts): (&[AnySort<'s>], Unfolds, &[SolverSort<'s>]),
        body: impl FnOnce(&mut Self, &[Term<'s>]) -> Result<Stated<'s>, NoTerm<'m>>,
    ) -> Truth<'m, 's> {
        todo!()
    }
}

impl<'m, 's> World<'m> for Solving<'m, '_, 's> {
    type Ranges = Ranges<'m, 's>;
    type Callee = Callee<'m, 's>;
    type Func = Func<'m, 's>;

    fn fresh(&mut self, sort: &Sort<'m, 's>, of: Entity<'m>) -> Value<'m, 's> {
        todo!()
    }

    fn assume(&mut self, holds: Truth<'m, 's>, from: Given<'m>) {
        todo!()
    }

    /// A case's test joins the tests around it while its value is read.
    fn under<T>(&mut self, test: Truth<'m, 's>, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    /// A place's own facts hold at goal level, outside any case test,
    /// enclosing binder, or held call body.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    fn nested_ask<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    fn read_open(&mut self, why: ReadOpen<'m>, pin: Option<Truth<'m, 's>>) {
        todo!()
    }

    fn read_unstated(&mut self, why: ReadOpen<'m>) {
        todo!()
    }

    fn callee(&mut self, of: Calling<'m>) -> Callee<'m, 's> {
        todo!()
    }

    fn computed_callee(&mut self, of: Calling<'m>) -> Callee<'m, 's> {
        todo!()
    }

    fn function(
        &mut self,
        of: &Callee<'m, 's>,
        takes: &[Sort<'m, 's>],
        gives: &Sort<'m, 's>,
    ) -> Func<'m, 's> {
        todo!()
    }

    fn apply(&mut self, f: &Func<'m, 's>, _: CallAt<'m>, args: &[Value<'m, 's>]) -> Value<'m, 's> {
        todo!()
    }

    fn return_verified(
        &mut self,
        of: fair_sema::model::declared::Declared<
            'm,
            fair_sema::model::declared::kind::CallableDecl,
        >,
    ) -> bool {
        todo!()
    }

    fn call(
        &mut self,
        f: &Func<'m, 's>,
        at: CallAt<'m>,
        args: Vec<Value<'m, 's>>,
        sort: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self) -> Value<'m, 's>,
        contract: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn made(&mut self, _: CallAt<'m>, _: Vec<(Value<'m, 's>, Sort<'m, 's>)>) -> Truth<'m, 's> {
        todo!()
    }

    fn gave(
        &mut self,
        _: CallAt<'m>,
        _: Vec<(Value<'m, 's>, Sort<'m, 's>)>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn over_items(&mut self, items: Vec<Value<'m, 's>>, _: &Sort<'m, 's>) -> Ranges<'m, 's> {
        todo!()
    }

    fn over_collection(&mut self, of: Value<'m, 's>, sort: &Sort<'m, 's>) -> Ranges<'m, 's> {
        todo!()
    }

    fn over_sort(
        &mut self,
        sort: &Sort<'m, 's>,
        _: fair_interp::interp::handles::Unmeant<'m>,
        holds: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Ranges<'m, 's> {
        todo!()
    }

    fn over_range(
        &mut self,
        (low, high): (Value<'m, 's>, Value<'m, 's>),
        count: Option<usize>,
        sort: &Sort<'m, 's>,
    ) -> Ranges<'m, 's> {
        todo!()
    }

    fn every(
        &mut self,
        over: Ranges<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    fn some(
        &mut self,
        over: Ranges<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// Counts elements matching `body`:
    /// - finite sets and literal lists fold to exact indicator sums,
    /// - single-variable symbolic lists use canonical `Engine::seq_count` symbols
    ///   (congruent across equal lists with algebraic sequence laws),
    /// - single-variable symbolic sets use canonical `Engine::set_filter` symbols
    ///   (congruent across equal sets),
    /// - single-variable counts inside a binder fall back to a fresh filtered set,
    /// - counts over several variables count tuples, as [`Self::count_tuples`] says.
    fn count(
        &mut self,
        over: Ranges<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// Exact linear sum for finite item lists (guarding distinctness for set
    /// literals), and uninterpreted total with sound empty, non-negativity,
    /// per-element bound, and singleton axioms for unbounded collections.
    fn sum(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// A list mapped place by place is the list of what each element gives.
    /// Any other image is a collection of its own whose members are exactly
    /// the values the taken members give.
    fn image(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The value chosen is one of the taken members' values, and no taken
    /// member's value comes before it.
    fn extreme(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        greatest: bool,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The member chosen is one of the taken members, and no taken member is
    /// ahead of it by the keys in turn.
    fn first_by(
        &mut self,
        over: Ranges<'m, 's>,
        keys: &mut dyn FnMut(
            &mut Self,
            &Value<'m, 's>,
        ) -> (Option<Truth<'m, 's>>, Vec<(Value<'m, 's>, bool)>),
        greatest: bool,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn law(
        &mut self,
        params: &[Sort<'m, 's>],
        vars: &[Sort<'m, 's>],
        body: &mut dyn FnMut(
            &mut Self,
            &[Value<'m, 's>],
        ) -> (Truth<'m, 's>, Vec<Vec<Value<'m, 's>>>),
        met: bool,
        from: Given<'m>,
    ) -> bool {
        todo!()
    }
}
