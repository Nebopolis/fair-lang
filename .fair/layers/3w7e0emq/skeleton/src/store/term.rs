//! The store of terms: each built once, by constructors that fold what is
//! already decided, so a term's place is its identity.

use std::collections::HashMap;
use std::hash::Hash;

use fair_base::OutOfRange;
use fair_lang_base::{Arena, Rational};

use super::head::{
    Combine, DecimalHead, DecimalOp, MakeHead, MapHead, MapOp, Moving, SeqHead, SeqOp, SetOp,
    Symbol,
};
use super::node::{Chosen, ConstantValue, Node, Owned, Unfolds, forms};
use super::num::NumSort;
use super::sort::held::{AnySort, Data, Family, FinValue, FnSym, MapSort, SeqSort, SetSort, Sort};
use super::sort::sealed::Numbered;
use super::sort::{SortForm, Sorted as _, TermId};
use super::value::{DataValue, Value};
use crate::answer::{Checked, Defect, Error, NotBuilt, Unanswered};
use crate::difference::Gaps;
use crate::linear::{ArithVar, Compared, Linear, Order, Polarity, Sides};
use crate::profile::{SearchStats, SearchTrace};

/// A part of a sequence: one element written, or a sequence whole.
#[derive(Clone, Copy)]
enum Piece {
    Element(TermId),
    Whole(TermId),
}

/// How parts are joined into one bool term.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Join {
    /// Every part holds.
    All,
    /// Some part holds.
    Any,
}

/// A term in the store.
#[derive(Debug)]
pub(crate) struct Entry {
    pub(crate) node: Node,
    pub(crate) sort: Sort,
    /// The numbers of the bound variables the term reads and does not bind.
    pub(crate) free: Box<[usize]>,
}

/// A function: its family, the sorts it takes and gives, and whether the
/// caller computes its value at any argument values.
#[derive(Debug)]
pub(crate) struct Function {
    pub(crate) family: Family,
    pub(crate) takes: Box<[Sort]>,
    pub(crate) result: Sort,
    pub(crate) computed: bool,
}

/// The sort of the form.
fn of_form(form: SortForm<'static>) -> Sort {
    todo!()
}

/// The node of a constant.
fn constant(written: ConstantValue) -> Node {
    todo!()
}

/// The node of the head at the arguments.
fn applied(head: Symbol, args: Box<[TermId]>) -> Node {
    todo!()
}

/// The head of the sequence operation of the form on sequences of the sort.
fn seq_head(sort: SeqSort, op: SeqOp) -> Symbol {
    todo!()
}

/// Ground universe set registered for a type domain (`∀ x ∈ T · ...`):
/// `set` holds every value of `var`'s sort for which `given ∧ holds` holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SortUniverse {
    pub(crate) set: TermId,
    pub(crate) var: TermId,
    pub(crate) given: TermId,
    pub(crate) holds: TermId,
}

/// Registered sequence element-count function `func: Seq[T] → Int`
/// counting elements `var` of a sequence satisfying `pred`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SeqCount {
    pub(crate) func: FnSym,
    pub(crate) var: TermId,
    pub(crate) pred: TermId,
}

/// Every term of one engine, the keys of its variables and families, and
/// what its sorts and functions were declared as.
pub(crate) struct Store<K> {
    terms: Arena<Entry>,
    /// How many terms were asked for, each made or found made before.
    built: u64,
    index: HashMap<Node, TermId>,
    keys: HashMap<K, usize>,
    /// The key at each place `keys` gives.
    placed: Vec<K>,
    fns: Vec<Function>,
    families: usize,
    /// The finite and opaque sorts made by a key, one for each key.
    named_sorts: HashMap<K, Sort>,
    /// The member sort of each set sort.
    set_sorts: Vec<Sort>,
    /// The member sort of each sequence sort.
    seq_sorts: Vec<Sort>,
    /// The key and value sorts of each map sort.
    map_sorts: Vec<(Sort, Sort)>,
    /// What each data sort's values are made of.
    data: HashMap<AnySort, Data>,
    /// Each sort of a data family: the family's sort at its parameters,
    /// and the sorts put for them. The family's own sort is one, at its
    /// parameters.
    data_forms: HashMap<AnySort, (AnySort, Box<[Sort]>)>,
    /// Each family's sort at the sorts put for its parameters.
    data_sorts: HashMap<(AnySort, Box<[Sort]>), AnySort>,
    sorts: usize,
    /// How many binders are open.
    open: usize,
    /// What each application with a held definition is: a truth a
    /// question enters only once a model needs it.
    held: HashMap<TermId, TermId>,
    /// Ground sort-universe sets registered by `Engine::sort_universe`.
    universes: HashMap<TermId, SortUniverse>,
    /// Sequence element-count specifications registered by `Engine::seq_count`.
    seq_counts: HashMap<FnSym, SeqCount>,
    /// Canonical `FnSym` per `(seq_sort, var, pred)` for congruent sequence counts.
    seq_count_fns: HashMap<(SeqSort, TermId, TermId), FnSym>,
    /// Canonical `FnSym` per `(set_sort, var, pred)` for congruent filtered subsets.
    set_filter_fns: HashMap<(SetSort, TermId, TermId), FnSym>,
    /// Filtered-subset specifications `(var, pred)` registered by `Engine::set_filter`.
    set_filters: HashMap<FnSym, (TermId, TermId)>,
    /// Whether per-search solver telemetry is collected.
    pub(crate) profiling: bool,
    /// Search telemetry accumulated across calls when `profiling` is enabled.
    pub(crate) searches: Vec<SearchStats>,
    /// Compact trace captured when the most recent search ended unanswered.
    pub(crate) halted: Option<SearchTrace>,
    /// How many held definitions the questions of this store that answered
    /// entered, as each question's tree counts them.
    #[cfg(test)]
    pub(crate) entered: usize,
}

/// How far a store had come, of what a search of a question makes: terms,
/// the sorts of collections, fresh sorts with the data sorts of families at
/// new sorts, and functions and their families, such as the ranks of data
/// values and the fields of those data sorts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct StoreMark {
    terms: usize,
    collections: (usize, usize, usize),
    sorts: usize,
    fns: usize,
    families: usize,
}

impl<K: Clone + Eq + Hash> Store<K> {
    /// How far the store has come.
    pub(crate) fn mark(&self) -> StoreMark {
        todo!()
    }

    /// The store as it was at `mark`: each term, sort, function and family
    /// made since goes, with what reads one, and its id names nothing until
    /// it is made again.
    pub(crate) fn back_to(&mut self, mark: StoreMark) {
        todo!()
    }

    pub(crate) fn new() -> Store<K> {
        todo!()
    }

    /// Registers `univ` as the ground sort-universe specification for `univ.set`.
    pub(crate) fn register_universe(&mut self, univ: SortUniverse) {
        todo!()
    }

    /// The registered sort-universe specification for `set`, if any.
    pub(crate) fn universe_of(&self, set: TermId) -> Option<SortUniverse> {
        todo!()
    }

    /// Canonical sequence element-count function for `(seq_sort, var, pred)`,
    /// registering a fresh `FnSym` on first use so equal sequences share one symbol.
    pub(crate) fn seq_count_fn(&mut self, seq_sort: SeqSort, var: TermId, pred: TermId) -> FnSym {
        todo!()
    }

    /// The registered sequence element-count specification for `func`, if any.
    pub(crate) fn seq_count_of(&self, func: FnSym) -> Option<SeqCount> {
        todo!()
    }

    /// Applies a registered sequence element-count function `func` to `seq`.
    pub(crate) fn seq_count_apply(&mut self, func: FnSym, seq: TermId) -> TermId {
        todo!()
    }

    /// Canonical filtered-subset function `Set[T] → Set[T]` for `(set_sort, var, pred)`.
    pub(crate) fn set_filter_fn(&mut self, set_sort: SetSort, var: TermId, pred: TermId) -> FnSym {
        todo!()
    }

    /// Predicate `(bound_var, pred)` captured by a canonical `SeqCount` or `set_filter`
    /// function symbol on `node`, if any.
    pub(crate) fn hidden_pred(&self, node: &Node) -> Option<(TermId, TermId)> {
        todo!()
    }

    /// Applies a canonical filtered-subset function `func` to `set`.
    pub(crate) fn set_filter_apply(&mut self, func: FnSym, set: TermId) -> TermId {
        todo!()
    }

    /// How many terms were asked for so far, each made or found made
    /// before: the work the store has done.
    pub(crate) fn built(&self) -> u64 {
        todo!()
    }

    /// Total number of interned terms in the store.
    pub(crate) fn term_count(&self) -> usize {
        todo!()
    }

    pub(crate) fn get(&self, id: TermId) -> &Entry {
        todo!()
    }

    pub(crate) fn sort(&self, id: TermId) -> Sort {
        todo!()
    }

    /// The application the term is, where it is one.
    pub(crate) fn app(&self, id: TermId) -> Option<&forms::App> {
        todo!()
    }

    /// The function the handle names.
    pub(crate) fn function(&self, f: FnSym) -> &Function {
        todo!()
    }

    /// The member sort of the set sort.
    pub(crate) fn member_of(&self, set: SetSort) -> Sort {
        todo!()
    }

    /// The element sort of the sequence sort.
    pub(crate) fn element_of(&self, seq: SeqSort) -> Sort {
        todo!()
    }

    /// The key and value sorts of the map sort.
    pub(crate) fn entries_of(&self, map: MapSort) -> (Sort, Sort) {
        todo!()
    }

    /// The count of the set sorts made, each made after its member sort.
    pub(crate) fn set_sorts(&self) -> usize {
        todo!()
    }

    /// The member sort of a set term's sort, where it is a set.
    pub(crate) fn member_sort(&self, set: TermId) -> Option<(SetSort, Sort)> {
        todo!()
    }

    /// The sort of a sequence term, and the sort of its elements, where it
    /// is a sequence.
    pub(crate) fn element_sort(&self, seq: TermId) -> Option<(SeqSort, Sort)> {
        todo!()
    }

    /// The sort of a map term, and its key and value sorts, where it is a
    /// map.
    pub(crate) fn entry_sorts(&self, map: TermId) -> Option<(MapSort, Sort, Sort)> {
        todo!()
    }

    /// What the data sort's values are made of, where it is one.
    pub(crate) fn data(&self, sort: Sort) -> Option<&Data> {
        todo!()
    }

    /// Whether `f` reads a field or the variant of the values of a data
    /// sort.
    pub(crate) fn reads_data(&self, f: FnSym) -> bool {
        todo!()
    }

    /// A new sort's number, unlike every other's.
    pub(crate) fn fresh_sort(&mut self) -> usize {
        todo!()
    }

    /// The sort of the form `form` reads with the key: the one made with
    /// it, where it is of that form, else one `made` makes. A key made into
    /// a sort of another form is refused.
    pub(crate) fn sort_named<T: Copy + Into<Sort>>(
        &mut self,
        key: K,
        form: impl Fn(Sort) -> Option<T>,
        made: impl FnOnce(&mut Store<K>) -> T,
    ) -> Result<T, Error> {
        todo!()
    }

    /// Makes the opaque sort a data sort whose values `data` gives: each
    /// function it names reads a value of the sort, and a finite tag's sort
    /// has one value for each variant. A sort declared twice is declared
    /// alike.
    pub(crate) fn declare(&mut self, sort: AnySort, data: Data) -> Result<(), Error> {
        todo!()
    }

    /// Holds `data` as what the sort's values are made of, and declares
    /// each sort of its family at other sorts alike.
    fn declared(&mut self, sort: AnySort, data: Data) {
        todo!()
    }

    /// The data family with the key, over the opaque sorts `params`: its
    /// sort at its parameters, which [`Store::declare`] declares. A key
    /// made into a sort of another form or over other parameters is
    /// refused.
    pub(crate) fn data_family(&mut self, key: K, params: &[AnySort]) -> Result<AnySort, Error> {
        todo!()
    }

    /// The sort of the family whose sort at its parameters is `family`,
    /// at `parts` put for them, declared as the family is at those sorts.
    pub(crate) fn data_at(&mut self, family: AnySort, parts: &[Sort]) -> Result<AnySort, Error> {
        todo!()
    }

    /// The sort of the family `family` at `parts`, one for each of its
    /// parameters.
    fn family_at(&mut self, family: AnySort, parts: Box<[Sort]>) -> AnySort {
        todo!()
    }

    /// Declares the sort of a family at some sorts as the family's
    /// declaration reads at them: each function at those sorts reads a
    /// value of the sort, so it needs no check.
    fn declare_instance(&mut self, sort: AnySort) {
        todo!()
    }

    /// The family and the sorts put for its parameters of a data sort of
    /// a family.
    fn data_form(&self, sort: AnySort) -> Option<&(AnySort, Box<[Sort]>)> {
        todo!()
    }

    /// The terms a term is built from.
    pub(crate) fn parts(node: &Node) -> Vec<TermId> {
        todo!()
    }

    fn sort_of(&self, node: &Node) -> Sort {
        todo!()
    }

    /// The sort of the head at the arguments.
    fn applied_sort(&self, head: Symbol, args: &[TermId]) -> Sort {
        todo!()
    }

    fn intern(&mut self, node: Node) -> TermId {
        todo!()
    }

    /// The number of the bound variable a term is.
    fn local_of(&self, var: TermId) -> Option<usize> {
        todo!()
    }

    /// The truth the term is, where it is one written.
    pub(crate) fn truth_of(&self, t: TermId) -> Option<bool> {
        todo!()
    }

    /// Whether `t` is a top-level structural constructor (data `Make`, listed set, or listed sequence).
    pub(crate) fn is_constructed(&self, t: TermId) -> bool {
        todo!()
    }

    /// Whether `t` is a small pure structural DAG with no quantifiers, conditionals,
    /// or uninterpreted function calls.
    pub(crate) fn is_pure_structural(&self, root: TermId) -> bool {
        todo!()
    }

    /// Whether `root` contains any `Every` or `Forall` subterm.
    pub(crate) fn has_quantifier(&self, root: TermId) -> bool {
        todo!()
    }

    /// Whether `root` contains any `Every` subterm ranging over a registered `SortUniverse`.
    pub(crate) fn contains_universe(&self, root: TermId) -> bool {
        todo!()
    }

    pub(crate) fn konst(&mut self, b: bool) -> TermId {
        todo!()
    }

    /// The term of the truth, where one was built.
    pub(crate) fn truth_term(&self, b: bool) -> Option<TermId> {
        todo!()
    }

    pub(crate) fn var(&mut self, sort: Sort, key: K) -> TermId {
        todo!()
    }

    /// The variables the terms are built of whose key `input` holds of, and
    /// each application they are built of that reads such variables alone
    /// and no bound one, each once.
    pub(crate) fn inputs(&self, roots: &[TermId], input: &dyn Fn(&K) -> bool) -> Vec<TermId> {
        todo!()
    }

    /// Whether a predicate captured by `SeqCount` or `set_filter` reads only its
    /// own bound variable `var` (plus inner binder variables) and variables for
    /// which `input` holds.
    fn pred_only_inputs(&self, pred: TermId, var: TermId, input: &dyn Fn(&K) -> bool) -> bool {
        todo!()
    }

    /// What `valued` gives each term, as terms: each truth, number and
    /// value of a finite sort, each char, sequence, set and data value written
    /// out, and of the other values and sets, which two are one and which
    /// set holds which value, and of the time points, the two gaps against
    /// the first that fix each difference. Whether one is or holds a number or is
    /// a time point.
    pub(crate) fn diagram(
        &mut self,
        valued: &[(TermId, Value)],
    ) -> Result<(Vec<TermId>, bool), Unanswered> {
        todo!()
    }

    /// The keys of the variables the terms read, each once.
    pub(crate) fn reads(&self, terms: &[TermId]) -> Vec<&K> {
        todo!()
    }

    /// The variables the terms read whose key `picks` holds of, each once.
    pub(crate) fn vars(&self, terms: &[TermId], picks: &dyn Fn(&K) -> bool) -> Vec<TermId> {
        todo!()
    }

    /// The variables the terms read, each once, with its key.
    fn vars_read(&self, terms: &[TermId]) -> impl Iterator<Item = (TermId, &K)> {
        todo!()
    }

    /// Opens a binder: the variable it binds, numbered by how many binders
    /// are open around it, so two bodies built alike are one term.
    pub(crate) fn open(&mut self, sort: Sort) -> TermId {
        todo!()
    }

    /// Whether any binder is currently open.
    pub(crate) const fn is_open(&self) -> bool {
        todo!()
    }

    /// Whether a binder is open or a term of `ids` reads a bound variable no
    /// binder binds.
    pub(crate) fn reads_bound(&self, ids: impl IntoIterator<Item = TermId>) -> bool {
        todo!()
    }

    /// Closes the binder opened last.
    pub(crate) fn close(&mut self) {
        todo!()
    }

    pub(crate) fn value(&mut self, value: FinValue) -> TermId {
        todo!()
    }

    pub(crate) fn not(&mut self, t: TermId) -> TermId {
        todo!()
    }

    /// The parts joined: nested joins of the same kind flattened, decided
    /// parts folded, each part once.
    fn junction(&mut self, parts: impl IntoIterator<Item = TermId>, join: Join) -> TermId {
        todo!()
    }

    pub(crate) fn and(&mut self, parts: impl IntoIterator<Item = TermId>) -> TermId {
        todo!()
    }

    pub(crate) fn or(&mut self, parts: impl IntoIterator<Item = TermId>) -> TermId {
        todo!()
    }

    /// The terms a bool term holds through: an `and`'s parts, else the term
    /// itself.
    pub(crate) fn conjuncts(&self, t: TermId) -> Vec<TermId> {
        todo!()
    }

    pub(crate) fn implies(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    pub(crate) fn iff(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    /// The value of `then` where `cond` holds, else of `other`, two terms
    /// whose sorts meet. Of truths it is the connective.
    pub(crate) fn ite(&mut self, cond: TermId, then: TermId, other: TermId) -> TermId {
        todo!()
    }

    /// A numeric term as a sum.
    pub(crate) fn linear(&self, t: TermId) -> Linear {
        todo!()
    }

    /// The term of a sum: the variable itself where the sum is one.
    pub(crate) fn num(&mut self, sum: Linear) -> TermId {
        todo!()
    }

    /// The term of a sum, with the sort of numbers it is of.
    pub(crate) fn number(&mut self, sum: Linear) -> Numbered {
        todo!()
    }

    pub(crate) fn product(&mut self, a: TermId, b: TermId) -> Checked<Numbered> {
        todo!()
    }

    /// `sum ≤ 0` or `sum < 0`.
    pub(crate) fn bound(&mut self, sum: &Linear, order: Order) -> Checked<TermId> {
        todo!()
    }

    /// `a ≤ b` or `a < b`.
    pub(crate) fn compare(&mut self, a: TermId, b: TermId, order: Order) -> Checked<TermId> {
        todo!()
    }

    /// `a ≤ b`.
    pub(crate) fn at_most(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        todo!()
    }

    /// `a < b`.
    pub(crate) fn below(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        todo!()
    }

    /// `later − earlier ≤ most` of two time points, as a leaf of difference
    /// logic or its negation, or its truth where the two are one.
    pub(crate) fn within(&mut self, earlier: TermId, later: TermId, most: i128) -> Checked<TermId> {
        todo!()
    }

    /// The term of a gap leaf at its polarity, or of its truth.
    fn gaps_leaf(&mut self, gaps: Compared<(Gaps, Polarity)>) -> TermId {
        todo!()
    }

    /// Whether two terms are one value, where the store knows it without a
    /// model: a term is itself, and two different constants are unlike.
    fn known_same(&self, a: TermId, b: TermId) -> Option<bool> {
        todo!()
    }

    /// The leaf of equality over two terms, whatever their sort.
    pub(crate) fn same_leaf(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    /// That two terms of one sort are one value, as their sort states it.
    pub(crate) fn same(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        todo!()
    }

    /// Canonical constructor equality: `Make(v1, a) = Make(v2, b)` folds to
    /// `false` for distinct variants and `⋀ a_i = b_i` for the same variant.
    fn same_any(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        todo!()
    }

    /// Canonical literal set size equality: `size({x_0, ..., x_{k-1}}) = n`
    /// folds out-of-range counts to `false`, `n = 0` to `k = 0`, `n = 1 = k`
    /// to `true`, and `n = k <= 16` to pairwise distinctness `⋀ x_i ≠ x_j`.
    fn same_listed_set_size(&mut self, a: TermId, b: TermId) -> Checked<Option<TermId>> {
        todo!()
    }

    /// That two sequences are one, with the elements written that both
    /// start or both end with taken off: two constants that differ there
    /// make them two.
    fn same_seqs(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    /// The sequence operation the term applies and its arguments, where it
    /// applies one.
    pub(crate) fn seq_app(&self, t: TermId) -> Option<(SeqOp, &[TermId])> {
        todo!()
    }

    /// A sequence as the parts its joins and lists written are made of.
    fn pieces(&self, t: TermId) -> Vec<Piece> {
        todo!()
    }

    /// The sequence of the sort that `pieces` make, joined in order.
    fn joined(&mut self, sort: SeqSort, pieces: &[Piece]) -> TermId {
        todo!()
    }

    /// That the finite term has the value: the leaf of equality with the
    /// value's term.
    pub(crate) fn is(&mut self, t: TermId, value: FinValue) -> TermId {
        todo!()
    }

    /// The constant the term is, where it is one: a truth, a value of a
    /// finite sort or a char, each unlike every other.
    pub(crate) fn constant(&self, t: TermId) -> Option<ConstantValue> {
        todo!()
    }

    /// Whether the term is a constant.
    pub(crate) fn is_constant(&self, t: TermId) -> bool {
        todo!()
    }

    /// The int the term is, where it is one written.
    pub(crate) fn int_of(&self, t: TermId) -> Option<i128> {
        todo!()
    }

    pub(crate) fn char(&mut self, c: char) -> TermId {
        todo!()
    }

    /// How many values the sort has, where a set of them could hold them
    /// all.
    pub(crate) fn count_of(&self, sort: Sort) -> Option<i128> {
        todo!()
    }

    /// The set the operation makes of `args`, each of the set sort, applying
    /// canonical algebraic identities for listed and combined sets.
    pub(crate) fn set_op(&mut self, op: SetOp, args: &[TermId]) -> TermId {
        todo!()
    }

    /// The sequence of the sort with the elements written.
    pub(crate) fn listed(&mut self, sort: SeqSort, elements: &[TermId]) -> TermId {
        todo!()
    }

    /// The elements of a sequence written, where it is one.
    pub(crate) fn written(&self, t: TermId) -> Option<&[TermId]> {
        todo!()
    }

    /// The members of a set written, where it is one.
    pub(crate) fn written_set(&self, t: TermId) -> Option<&[TermId]> {
        todo!()
    }

    /// The text written, as a sequence of chars.
    pub(crate) fn text(&mut self, sort: SeqSort, text: &str) -> TermId {
        todo!()
    }

    /// The sequence operation on `args`, the first a sequence, each of the
    /// sort the operation takes at its place.
    pub(crate) fn seq_op(&mut self, op: SeqOp, args: &[TermId]) -> Result<TermId, Error> {
        todo!()
    }

    /// The sequence operation on `args`, the first of the sequence sort
    /// and each of the sort the operation takes at its place, folded where
    /// the sequences it reads are written and the places are ints written.
    pub(crate) fn seq_built(&mut self, sort: SeqSort, op: SeqOp, args: &[TermId]) -> TermId {
        todo!()
    }

    /// What of the base-ten text of the int `n` the operation gives, over
    /// the text sort: the text itself, folded where `n` is written.
    pub(crate) fn decimal_built(&mut self, text: SeqSort, op: DecimalOp, n: TermId) -> TermId {
        todo!()
    }

    /// `a`'s elements, then `b`'s, of two sequences of the sort.
    pub(crate) fn join(&mut self, sort: SeqSort, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    /// The length of the sequence, where its term was built.
    pub(crate) fn length_of(&self, seq: TermId) -> Option<TermId> {
        todo!()
    }

    /// The map of the sort with no key.
    pub(crate) fn empty_map(&mut self, sort: MapSort) -> TermId {
        todo!()
    }

    /// The set of the keys of a map of the sort: none of the empty map.
    pub(crate) fn keys(&mut self, sort: MapSort, map: TermId) -> TermId {
        todo!()
    }

    /// What a map of the sort holds under the key.
    pub(crate) fn get_at(
        &mut self,
        sort: MapSort,
        map: TermId,
        key: TermId,
    ) -> Result<TermId, Error> {
        todo!()
    }

    /// Whether the arguments fit the parameters: one for each, each of a
    /// sort that stands where its parameter's is asked.
    pub(crate) fn fits(&self, takes: &[Sort], args: &[TermId]) -> Result<(), Error> {
        todo!()
    }

    /// The value of the data sort the variant at the place makes of
    /// `fields`.
    pub(crate) fn make(
        &mut self,
        sort: AnySort,
        variant: usize,
        fields: &[TermId],
    ) -> Result<TermId, Error> {
        todo!()
    }

    /// The term that gives a value of the data sort's variant at `place` as
    /// its tag gives it: a truth of two variants, the value of the tag's
    /// finite sort of more. None of a record, or a place the tag gives no
    /// value at.
    pub(crate) fn variant_tag(&mut self, data: &Data, place: usize) -> Option<TermId> {
        todo!()
    }

    pub(crate) fn apply(&mut self, f: FnSym, args: &[TermId]) -> Result<TermId, Error> {
        todo!()
    }

    /// That `member` is in a set of the sort.
    pub(crate) fn member(
        &mut self,
        sort: SetSort,
        member: TermId,
        set: TermId,
    ) -> Result<TermId, Error> {
        todo!()
    }

    /// Membership of a term already known to be of the set's member sort.
    pub(crate) fn in_set(&mut self, member: TermId, set: TermId) -> TermId {
        todo!()
    }

    pub(crate) fn every(&mut self, set: TermId, var: TermId, body: TermId) -> TermId {
        todo!()
    }

    pub(crate) fn size(&mut self, set: TermId) -> TermId {
        todo!()
    }

    pub(crate) fn witness(&mut self, sort: Sort, of: TermId, at: Chosen) -> TermId {
        todo!()
    }

    /// The int as a term.
    pub(crate) fn int(&mut self, n: i128) -> TermId {
        todo!()
    }

    /// `sum` with each term it reads rewritten as `how` says.
    fn rewrite_sum<R: Rewrite<K>>(&mut self, sum: &Linear, how: &mut R) -> Checked<Linear> {
        todo!()
    }

    /// `t` with `with` put in for the variable `var`, bound or not. `with`
    /// is of the variable's sort, so each rebuilt term is sorted as the one
    /// it stands for.
    pub(crate) fn subst(&mut self, t: TermId, var: TermId, with: TermId) -> Checked<TermId> {
        todo!()
    }

    /// `t` rebuilt as `how` says, each term once however many terms read it.
    fn rewrite<R: Rewrite<K>>(&mut self, t: TermId, how: &mut R) -> Checked<TermId> {
        todo!()
    }

    /// `t` with its parts rewritten, each by the constructor that folds it,
    /// so each rebuilt term is sorted as its parts now are.
    fn rebuilt<R: Rewrite<K>>(&mut self, t: TermId, how: &mut R) -> Checked<TermId> {
        todo!()
    }

    pub(crate) fn forall(
        &mut self,
        params: Box<[AnySort]>,
        vars: Box<[TermId]>,
        body: TermId,
        triggers: Box<[Box<[TermId]>]>,
        unfolds: Unfolds,
    ) -> TermId {
        todo!()
    }

    /// A family unlike every other.
    pub(crate) fn family(&mut self) -> Family {
        todo!()
    }

    /// The one function of `family` that takes `takes` and gives `result`.
    pub(crate) fn function_at(&mut self, family: Family, takes: &[Sort], result: Sort) -> FnSym {
        todo!()
    }

    /// Marks the function as one whose value the caller computes.
    pub(crate) fn compute(&mut self, f: FnSym) {
        todo!()
    }

    /// Whether the caller computes the function's value.
    pub(crate) fn computes(&self, f: FnSym) -> bool {
        todo!()
    }

    /// Holds `defines` of the application `app`, with what was held of it
    /// before.
    pub(crate) fn hold_back(&mut self, app: TermId, defines: TermId) {
        todo!()
    }

    /// What is held of the application `app`, where something is.
    pub(crate) fn held(&self, app: TermId) -> Option<TermId> {
        todo!()
    }

    /// How many applications have a held definition.
    pub(crate) fn held_count(&self) -> usize {
        todo!()
    }

    /// Whether the two heads apply functions of one family, or are one
    /// head. An operation of a sort over a parameter matches it at any
    /// sort.
    pub(crate) fn one_head(&self, head: Symbol, other: Symbol) -> bool {
        todo!()
    }

    /// Whether a term writes `value`, of `sort`, out: a truth, a number, a
    /// value of a finite sort, a char, a sequence or a set of such, or a
    /// data value made of such. A value of an opaque sort or a map is
    /// written by none.
    pub(crate) fn writes_value(&self, value: &Value, sort: Sort) -> bool {
        todo!()
    }

    /// The term that writes `value`, of `sort`, out, where one does
    /// ([`Store::writes_value`]). Nothing is built where none does.
    pub(crate) fn value_term(&mut self, value: &Value, sort: Sort) -> Option<TermId> {
        todo!()
    }

    /// `value`, of `sort`, whole: a value of a data sort as its variant and
    /// the fields `row` gives each of its functions at it, through sets,
    /// sequences and maps, however far down. Where a data value's fields
    /// reach it again, as fields no row fixes reach the sort's default, it
    /// is the sort's first finite value there ([`Store::finite`]).
    pub(crate) fn whole(
        &self,
        value: Value,
        sort: Sort,
        row: &dyn Fn(FnSym, &Value) -> Value,
    ) -> Value {
        todo!()
    }

    /// `value`, of `sort`, whole ([`Store::whole`]), inside the data
    /// values `above`, each with its sort.
    fn whole_below(
        &self,
        value: Value,
        sort: Sort,
        above: &mut Vec<(Sort, Value)>,
        row: &dyn Fn(FnSym, &Value) -> Value,
    ) -> Value {
        todo!()
    }

    /// The first finite value of `sort` made outside the data sorts
    /// `within`: of a data sort, its first variant with such a value of
    /// each field, and of any other sort, its default. None where it has
    /// none.
    fn finite(&self, sort: Sort, within: &mut Vec<Sort>) -> Option<Value> {
        todo!()
    }

    /// The one sort of the sets of `member`.
    pub(crate) fn set_sort(&mut self, member: Sort) -> SetSort {
        todo!()
    }

    /// The one sort of the sequences of `member`.
    pub(crate) fn seq_sort(&mut self, member: Sort) -> SeqSort {
        todo!()
    }

    /// The one sort of the maps of `key` to `value`.
    pub(crate) fn map_sort(&mut self, key: Sort, value: Sort) -> MapSort {
        todo!()
    }

    /// The sorts a sort is made of: a set's or a sequence's members, a
    /// map's keys and values, the sorts a data family's sort is at. Any
    /// other has none.
    fn sort_parts(&self, sort: Sort) -> Vec<Sort> {
        todo!()
    }

    /// The sort of the form of `sort` made of `parts` in its place.
    fn with_parts(&mut self, sort: Sort, parts: &[Sort]) -> Sort {
        todo!()
    }

    /// Whether two sorts are of one form: both sets, both maps, or both of
    /// one data family.
    pub(crate) fn one_form(&self, a: Sort, b: Sort) -> bool {
        todo!()
    }

    /// Whether `sort` is, or is made of, one of `params`.
    fn mentions(&self, sort: Sort, params: &[AnySort]) -> bool {
        todo!()
    }

    /// Whether a term of `sort` stands where `pattern` is asked, with each
    /// of `params` it reads standing for the sort `sorts` holds at its
    /// place, or, where that is open, for the sort that makes it stand.
    pub(crate) fn unify(
        &self,
        pattern: Sort,
        sort: Sort,
        params: &[AnySort],
        sorts: &mut [Option<Sort>],
    ) -> bool {
        todo!()
    }

    /// `sort` with each of `params` put as the sort at its place in `sorts`.
    /// A sort of collections over a parameter becomes the one of its form
    /// over the sort put, which is the sort of every term a trigger matched
    /// there.
    fn resorted(&mut self, sort: Sort, params: &[AnySort], sorts: &[Sort]) -> Sort {
        todo!()
    }

    /// The head with each of `params` in the sorts it names put as the
    /// sort at its place in `sorts`.
    fn resorted_head(&mut self, head: Symbol, params: &[AnySort], sorts: &[Sort]) -> Symbol {
        todo!()
    }

    /// The data sort `sort` with each of `params` put as the sort at its
    /// place in `sorts`: of a family, the family at its parts so put, and
    /// any other itself.
    fn resorted_data(&mut self, sort: AnySort, params: &[AnySort], sorts: &[Sort]) -> AnySort {
        todo!()
    }

    /// The function of `f`'s family at the sorts `f` takes and gives, with
    /// each of `params` put as the sort at its place in `sorts`.
    fn resorted_fn(&mut self, f: FnSym, params: &[AnySort], sorts: &[Sort]) -> FnSym {
        todo!()
    }

    /// The body of the law `law` at `values`, one for each of its
    /// variables, with each of its sort parameters put as the sort at its
    /// place in `sorts`.
    ///
    /// The body is rebuilt through the constructors that lowering builds
    /// terms with, so an instance holds the terms lowering would make at
    /// those sorts. That holds while lowering builds no term of a type
    /// parameter in a law's body other than through these constructors.
    pub(crate) fn instance(
        &mut self,
        law: &forms::Forall,
        values: &[TermId],
        sorts: &[Sort],
    ) -> Result<TermId, NotBuilt> {
        todo!()
    }
}

/// The place `n` of a sequence of `len` elements clamps to, as taking,
/// dropping and putting read it: 0 below 0, and the end past the end.
pub(crate) fn clamp(n: i128, len: usize) -> usize {
    todo!()
}

/// The element of `xs` at the place `i`, where `i` is a place of it.
pub(crate) fn element<T: Clone>(xs: &[T], i: i128) -> Option<T> {
    todo!()
}

/// What a sequence operation gives of elements it reads.
pub(crate) enum Folded<T> {
    /// The elements of a sequence.
    Elements(Vec<T>),
    /// The element at a place.
    Element(T),
    /// A count of elements.
    Length(usize),
    /// The members of a set of the sort.
    Members(SetSort, Vec<T>),
}

impl SeqOp {
    /// What it gives of the elements `xs`, where the int it reads is `n`
    /// and the elements it joins are `ys`: the one meaning of each
    /// operation the store folds and a model's evaluation computes. None
    /// where it reads an operand not given or a place `xs` has no element
    /// at, or the store does not fold it.
    pub(crate) fn folded<T: Clone>(
        self,
        xs: &[T],
        (n, ys): (Option<i128>, Option<&[T]>),
    ) -> Option<Folded<T>> {
        todo!()
    }
}

/// What writing a model value out does at each form: a store read checks
/// that a term writes it, and a store written to builds that term.
trait ValueWriter<K> {
    type Out;
    fn store(&self) -> &Store<K>;
    fn truth(&mut self, holds: bool) -> Self::Out;
    fn number(&mut self, q: Rational) -> Self::Out;
    fn int(&mut self, n: i128) -> Self::Out;
    fn fin(&mut self, value: FinValue) -> Self::Out;
    fn char(&mut self, c: char) -> Self::Out;
    fn listed(&mut self, sort: SeqSort, each: Vec<Self::Out>) -> Self::Out;
    fn set(&mut self, sort: SetSort, each: Vec<Self::Out>) -> Self::Out;
    fn made(&mut self, sort: AnySort, variant: usize, each: Vec<Self::Out>) -> Option<Self::Out>;
}

/// A store read, to check that a term writes a value out.
struct WriteCheck<'a, K>(&'a Store<K>);

/// A store written to, to build the term that writes a value out.
struct WriteBuild<'a, K>(&'a mut Store<K>);

impl<K: Clone + Eq + Hash> ValueWriter<K> for WriteCheck<'_, K> {
    type Out = ();

    fn store(&self) -> &Store<K> {
        todo!()
    }

    fn truth(&mut self, _: bool) {
        todo!()
    }

    fn number(&mut self, _: Rational) {
        todo!()
    }

    fn int(&mut self, _: i128) {
        todo!()
    }

    fn fin(&mut self, _: FinValue) {
        todo!()
    }

    fn char(&mut self, _: char) {
        todo!()
    }

    fn listed(&mut self, _: SeqSort, _: Vec<()>) {
        todo!()
    }

    fn set(&mut self, _: SetSort, _: Vec<()>) {
        todo!()
    }

    fn made(&mut self, _: AnySort, _: usize, _: Vec<()>) -> Option<()> {
        todo!()
    }
}

impl<K: Clone + Eq + Hash> ValueWriter<K> for WriteBuild<'_, K> {
    type Out = TermId;

    fn store(&self) -> &Store<K> {
        todo!()
    }

    fn truth(&mut self, holds: bool) -> TermId {
        todo!()
    }

    fn number(&mut self, q: Rational) -> TermId {
        todo!()
    }

    fn int(&mut self, n: i128) -> TermId {
        todo!()
    }

    fn fin(&mut self, value: FinValue) -> TermId {
        todo!()
    }

    fn char(&mut self, c: char) -> TermId {
        todo!()
    }

    fn listed(&mut self, sort: SeqSort, each: Vec<TermId>) -> TermId {
        todo!()
    }

    fn set(&mut self, sort: SetSort, each: Vec<TermId>) -> TermId {
        todo!()
    }

    fn made(&mut self, sort: AnySort, variant: usize, each: Vec<TermId>) -> Option<TermId> {
        todo!()
    }
}

/// `value`, of `sort`, written out by `to`, where a term writes it: a
/// truth, a number, a value of a finite sort, a char, a sequence or a set
/// of such, or a data value made of such. A value of an opaque sort or a
/// map is written by none.
fn write<K: Clone + Eq + Hash, W: ValueWriter<K>>(
    to: &mut W,
    value: &Value,
    sort: Sort,
) -> Option<W::Out> {
    todo!()
}

/// A change made through a term.
trait Rewrite<K> {
    /// What `t` becomes where the change decides it without its parts.
    fn whole(&mut self, store: &mut Store<K>, t: TermId) -> Option<TermId>;
    /// The head an application of `head` has after the change.
    fn head(&mut self, store: &mut Store<K>, head: Symbol) -> Symbol;
    /// What each term rebuilt so far became.
    fn done(&mut self) -> &mut HashMap<TermId, TermId>;
}

/// `with` put in for the variable `var`.
struct Subst {
    var: TermId,
    with: TermId,
    done: HashMap<TermId, TermId>,
}

impl<K: Clone + Eq + Hash> Rewrite<K> for Subst {
    fn whole(&mut self, store: &mut Store<K>, t: TermId) -> Option<TermId> {
        todo!()
    }

    fn head(&mut self, _: &mut Store<K>, head: Symbol) -> Symbol {
        todo!()
    }

    fn done(&mut self) -> &mut HashMap<TermId, TermId> {
        todo!()
    }
}

/// Each of a law's sort parameters put as the sort at its place in `sorts`.
struct Resort<'p> {
    params: &'p [AnySort],
    sorts: &'p [Sort],
    done: HashMap<TermId, TermId>,
}

impl<K: Clone + Eq + Hash> Rewrite<K> for Resort<'_> {
    fn whole(&mut self, store: &mut Store<K>, t: TermId) -> Option<TermId> {
        todo!()
    }

    fn head(&mut self, store: &mut Store<K>, head: Symbol) -> Symbol {
        todo!()
    }

    fn done(&mut self) -> &mut HashMap<TermId, TermId> {
        todo!()
    }
}
