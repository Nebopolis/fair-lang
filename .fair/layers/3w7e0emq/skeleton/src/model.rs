//! A model: a value for each variable, a table for each function and the
//! members of each set, read once from a search that ended with an
//! assignment. Every term's value is then computed from those, so the values
//! of two terms never contradict each other, and a model refutes a question
//! only after the question's own terms were evaluated in it.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use std::marker::PhantomData;

use batsat::Lit;
use fair_lang_base::Rational;

use crate::answer::{Defect, Limit, Unanswered, Unknown};
use crate::arith::Arith;
use crate::engine::{Place, QuestionTree, Theories};
use crate::equal::Equality;
use crate::linear::ArithVar;
use crate::store::head::{
    DecimalHead, DecimalOp, MakeHead, MapOp, Moving, SeqOp, SetOp, Symbol, Tabled, Truths,
};
use crate::store::node::{Node, forms};
use crate::store::sort::held::{Data, FnSym, Sort};
use crate::store::sort::sealed::SortKind;
use crate::store::sort::{BoolS, MapS, RatS, SeqS, SetS, SortForm, SortTag, TermId, TimeS};
use crate::store::term::{Folded, Store, clamp};
use crate::store::value::Value;
use crate::theory::{HoldsTheory, TheorySet};

/// What a model is read from.
pub(crate) struct Sources<'a, K> {
    pub(crate) store: &'a Store<K>,
    pub(crate) tree: &'a QuestionTree,
    /// Whether the search holds the literal true.
    pub(crate) holds: &'a dyn Fn(Lit) -> bool,
    /// The question's terms, which a model makes true.
    pub(crate) question: &'a [TermId],
}

/// A row of a head's table: the head and its argument values.
type RowAt = (Symbol, Box<[Value]>);

/// Which terms a model owes facts of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owing {
    /// Those the evaluation of the question reads.
    Read,
    /// Every term, as in the search a question falls back to where the
    /// search owing what is read does not decide it.
    Every,
}

/// What the evaluation of the question's terms, of the held definitions that
/// entered and of the instances the model has to keep reads in it: the terms
/// whose values it rests on. A model owes a fact only for what this reads.
pub(crate) struct Reads {
    terms: HashSet<TermId>,
    owing: Owing,
    /// Whether each of those terms evaluated to true: the first that did
    /// not, or did not evaluate, decides.
    holds: Result<bool, Unanswered>,
}

impl Reads {
    /// What a model not yet read reads: nothing.
    fn none() -> Reads {
        todo!()
    }

    /// Whether the model owes facts of the term: whether the evaluation
    /// rests on its value, or every term owes them.
    pub(crate) fn term(&self, t: TermId) -> bool {
        todo!()
    }

    /// Whether every term owes facts, as in main's search.
    pub(crate) fn every(&self) -> bool {
        todo!()
    }

    /// Whether each term of the question, and each held definition that
    /// entered it, evaluates to true in the model.
    pub(crate) fn holds(&self) -> Result<bool, Unanswered> {
        todo!()
    }

    /// The ties two applications at one row owe where the evaluation reads
    /// both: of their arguments that differ, and of themselves.
    fn owed<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        conflicts: Vec<Conflict>,
    ) -> Vec<(TermId, TermId)> {
        todo!()
    }
}

/// The model of an engine's terms that a search found. It is of the
/// engine's scope `'s`, and only that engine reads it.
#[derive(Clone, PartialEq, Debug)]
pub struct Model<'s> {
    /// The value of each variable, and of each value the engine chose.
    atoms: HashMap<TermId, Value>,
    /// The value of each head at argument values: a function's, a data
    /// value's made of its fields, and an element past a sequence's end or
    /// under no key of a map, which no fact names.
    tables: HashMap<(Tabled, Box<[Value]>), Value>,
    of: PhantomData<&'s ()>,
}

impl Model<'_> {
    /// Each atom term assigned a value in this model (including pure arithmetic
    /// terms that never entered the equality graph).
    pub(crate) fn atom_terms(&self) -> impl Iterator<Item = TermId> + '_ {
        todo!()
    }

    /// The data values a function that reads a field or a variant has a row
    /// at, by sort.
    fn read_data<K: Clone + Eq + Hash>(&self, store: &Store<K>) -> HashMap<Sort, BTreeSet<Value>> {
        todo!()
    }

    /// The row of the function's table at the argument values.
    pub(crate) fn row(&self, f: FnSym, args: &[Value]) -> Option<Value> {
        todo!()
    }

    /// The row of the head's table at the argument values.
    fn at(&self, head: Tabled, args: &[Value]) -> Option<Value> {
        todo!()
    }

    /// The value `f` gives at the argument values: its table's row, or
    /// the value of its result sort no fact fixes.
    pub(crate) fn applied<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        f: FnSym,
        args: &[Value],
    ) -> Value {
        todo!()
    }

    /// The value of the term in the model, whole: a value of a data sort as
    /// its variant and the fields the model's rows give, through sets,
    /// sequences and maps.
    ///
    /// # Errors
    /// A number is out of range.
    pub(crate) fn whole_value<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        t: TermId,
    ) -> Result<Value, Unanswered> {
        todo!()
    }

    /// `value`, of `sort`, whole: a value of a data sort as its variant and
    /// the fields its functions' rows give, through sets, sequences and
    /// maps.
    pub(crate) fn whole<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        value: Value,
        sort: Sort,
    ) -> Value {
        todo!()
    }
}

#[cfg(test)]
impl Valuation {
    /// A model that gives `atoms` their values, and each application of
    /// `applied` its value, at the values the model gives its arguments.
    /// `None` where two applications at one row are given two values.
    pub(crate) fn given<K: Clone + Eq + Hash>(
        store: &Store<K>,
        atoms: &[(TermId, Value)],
        applied: &[(TermId, Value)],
    ) -> Option<Valuation> {
        todo!()
    }
}

/// A model as the engine's own code holds it.
pub(crate) type Valuation = Model<'static>;

/// The pass that reads what the search and the theories hold for a term.
pub(crate) struct Reader<'a, K> {
    from: &'a Sources<'a, K>,
    /// The members of each class of sets.
    extents: HashMap<usize, BTreeSet<Value>>,
    /// The value of each term read, over those members.
    values: RefCell<HashMap<TermId, Result<Value, Unanswered>>>,
    /// The terms of each class, in the order equality made their nodes.
    classes: HashMap<usize, Vec<TermId>>,
    /// What the evaluation of the question reads, once the tables settle.
    reads: Reads,
}

impl<K: Clone + Eq + Hash> Reader<'_, K> {
    /// Whether the search held the bool term true.
    fn truth(&self, t: TermId) -> bool {
        todo!()
    }

    pub(crate) fn store(&self) -> &Store<K> {
        todo!()
    }

    /// Each term equality holds a class for.
    pub(crate) fn terms(&self) -> impl Iterator<Item = TermId> + '_ {
        todo!()
    }

    /// The class equality holds the term in, where it holds one.
    pub(crate) fn class(&self, t: TermId) -> Option<usize> {
        todo!()
    }

    /// The terms equality holds one value with `t`, `t` among them, in the
    /// order equality made their nodes.
    pub(crate) fn alike(&self, t: TermId) -> impl Iterator<Item = TermId> + '_ {
        todo!()
    }

    /// Whether equality holds the application or the membership true.
    pub(crate) fn holds(&self, t: TermId) -> bool {
        todo!()
    }

    /// What the evaluation of the question reads in the model.
    pub(crate) fn reads(&self) -> &Reads {
        todo!()
    }

    /// Whether equality holds the two terms one value.
    pub(crate) fn one(&self, t: TermId, u: TermId) -> bool {
        todo!()
    }

    /// The number arithmetic gave the term, which it reads as one unknown.
    pub(crate) fn number(&self, t: TermId) -> Rational {
        todo!()
    }

    /// The members the search holds in a set of the class of the set `t`.
    pub(crate) fn members(&self, t: TermId) -> BTreeSet<Value> {
        todo!()
    }

    /// The applications with a table head and no free variable, by term.
    fn applied(&self) -> BTreeMap<TermId, (Tabled, &forms::App)> {
        todo!()
    }

    /// What the search and the theories hold the term to be, where it is a
    /// value they hold one for: a variable, an application, a member. A
    /// constant is its own value, a term a theory values has that value,
    /// and the search holds a value for every bool and finite term.
    pub(crate) fn held(&self, t: TermId) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The members of each class of sets: the members the search holds in a
    /// set of the class. A member's value may read the members of sets of a
    /// later sort, as a map's reads its keys, so the extents are read again
    /// until no member's value changes: once for each set sort a value can
    /// hold, and once more.
    fn extents(&mut self) -> Result<(), Unanswered> {
        todo!()
    }

    /// The pairs of shared terms of one place, both read, that equality
    /// holds as one value and their own sort's theory as two, or the other
    /// way round: one pair for each class and each value past the first, so
    /// tying them leaves no two views of what the question reads.
    fn apart(&self) -> Result<Apart, Unanswered> {
        todo!()
    }

    /// What the evaluation of the question's terms, of the held definitions
    /// that entered and of the instances it has to keep reads in `model`. A
    /// term is read where the
    /// evaluation values it, or looks up the row of the model's table it is
    /// at, under a binder too; where it is the instance of a quantifier or
    /// a product the evaluation valued under a binder, at the members bound;
    /// where a read value is made of it, or it is made of a read one's; and
    /// where equality holds it one with a read term of a sort other than
    /// truth. The model owes facts of the terms `owing` names.
    fn read_by(&self, model: &Valuation, owing: Owing) -> Reads {
        todo!()
    }

    /// Whether `closed` is `open` with a term of the member each variable
    /// `bound` names put for it, as the instance of a binder's body at a
    /// member is.
    fn instance(
        &self,
        at: &mut Eval<'_, K>,
        open: TermId,
        closed: TermId,
        bound: &[(TermId, Value)],
        memo: &mut HashMap<(TermId, TermId), bool>,
    ) -> bool {
        todo!()
    }

    /// Whether each of `closed` is an instance of one of `open`, of as
    /// many parts in any order ([`Reader::instance`]).
    fn instances(
        &self,
        at: &mut Eval<'_, K>,
        open: &[TermId],
        closed: &[TermId],
        bound: &[(TermId, Value)],
        memo: &mut HashMap<(TermId, TermId), bool>,
    ) -> bool {
        todo!()
    }

    fn data_getter_apps(&self) -> HashMap<(FnSym, TermId), TermId> {
        todo!()
    }

    /// Marks tag or active-variant field getter applications as read for pairs
    /// `(a, b)` already tied by `DataTheory::Extensional` that remain in distinct
    /// equality classes, so field theories (such as `Sequences` or nested `Data`)
    /// must materialize genuinely distinct field values for the split field.
    fn read_extensional_fields(
        &self,
        extensional: &[crate::extensional::Alike],
        getter_apps: &HashMap<(FnSym, TermId), TermId>,
        model: &Valuation,
        read: &impl Fn(TermId) -> bool,
    ) -> Vec<TermId> {
        todo!()
    }

    /// The terms read with the application `t` where `read` holds of what
    /// they make: a member held of a read set, an element within a read
    /// sequence's length or its length, a read map's keys or a value
    /// under one of them; and the operands of a read value an operation
    /// makes of them.
    fn read_with(&self, t: TermId, read: &impl Fn(TermId) -> bool) -> Vec<TermId> {
        todo!()
    }
}

/// Two applications of one head the model's table holds one row of, which
/// the theories give two values.
struct Conflict {
    /// The application whose value the row holds.
    first: TermId,
    /// The application of another value.
    at: TermId,
}

/// The pairs of terms a model holds in two views.
#[derive(Default)]
pub(crate) struct Apart {
    /// Reads of a field or the variant of one data value that equality
    /// holds one value and their sort's theory two. The model's table holds
    /// one of them, so what the data theory states of the other may fail
    /// in it, and the model is none.
    pub(crate) read: Vec<(TermId, TermId)>,
    /// Other shared terms equality holds one value and their sort's theory
    /// two, and the arguments and values of two applications of one head
    /// that the model's table holds one row of: the arguments the
    /// theories give one value that equality holds apart.
    pub(crate) views: Vec<(TermId, TermId)>,
    /// Shared terms of one place their sort's theory gives one value and
    /// equality holds apart.
    pub(crate) values: Vec<(TermId, TermId)>,
}

/// An application of a function the caller computes, `f` at `parts`, with
/// the values the theories give its arguments and itself.
pub(crate) struct Row {
    pub(crate) app: TermId,
    pub(crate) f: FnSym,
    pub(crate) parts: Box<[TermId]>,
    pub(crate) args: Box<[Value]>,
    pub(crate) value: Value,
}

/// What a search that ended with an assignment is read as.
pub(crate) struct Read {
    pub(crate) model: Valuation,
    /// The pairs of shared terms held in two views in the model.
    pub(crate) apart: Apart,
    /// Each application of a function the caller computes.
    pub(crate) computed: Vec<Row>,
    /// Where the model differs from what each theory was told, of what the
    /// question reads.
    pub(crate) differs: <Theories as TheorySet>::Differs,
    /// What the evaluation of the question reads in the model.
    pub(crate) reads: Reads,
}

impl Valuation {
    /// The model of the assignment the search ended with, which owes facts
    /// of the terms `owing` names.
    pub(crate) fn read<K: Clone + Eq + Hash>(
        from: &Sources<'_, K>,
        owing: Owing,
    ) -> Result<Read, Unanswered> {
        todo!()
    }
}

/// Open-term cache for one active binder frame in [`Eval`].
struct OpenFrame {
    var: Option<usize>,
    values: HashMap<TermId, Result<Value, Unanswered>>,
}

/// The evaluation of terms in a model.
pub(crate) struct Eval<'a, K> {
    store: &'a Store<K>,
    model: &'a Model<'a>,
    /// The members the enclosing `Every` terms bind, innermost last.
    bound: Vec<(TermId, Value)>,
    /// The value of each term valued that reads no bound variable.
    closed: HashMap<TermId, Result<Value, Unanswered>>,
    /// The value of each term valued that reads a bound variable, per active
    /// binding frame: `holds_at` pushes a frame for the newly bound variable
    /// and pops it on return, keeping subterms that do not read that variable
    /// cached across inner iterations.
    open: Vec<OpenFrame>,
    /// Each row of a head's table this evaluation read, the fields a
    /// comparison of data values read among them.
    looked: RefCell<HashSet<RowAt>>,
    /// Each quantified or multiplied term this evaluation valued under a
    /// binder, with the members bound then.
    binders: Vec<(TermId, Vec<(TermId, Value)>)>,
    /// What each data value this evaluation made of its fields reads as,
    /// where the model holds no such value.
    made: HashMap<(FnSym, Value), Value>,
    /// The data values the model reads, by sort.
    read: OnceCell<HashMap<Sort, BTreeSet<Value>>>,
    /// How many terms this evaluation valued.
    #[cfg(test)]
    evaluations: usize,
}

impl<'a, K: Clone + Eq + Hash> Eval<'a, K> {
    pub(crate) fn new(store: &'a Store<K>, model: &'a Model<'a>) -> Eval<'a, K> {
        todo!()
    }

    /// Index of the innermost active binding frame that binds a free variable
    /// of `t`, or `None` when no active frame binds any free variable of `t`.
    fn open_frame(&self, t: TermId) -> Option<usize> {
        todo!()
    }

    /// The value of the term, as the sort `S` holds one.
    pub(crate) fn of<S: SortTag>(&mut self, t: TermId) -> Result<S::Value, Unanswered> {
        todo!()
    }

    /// Whether two values of `sort` are one: equal, or of a data sort with
    /// one variant and each field of it alike, however far down.
    pub(crate) fn alike(&self, sort: Sort, x: &Value, y: &Value) -> bool {
        todo!()
    }

    /// Whether two values of `sort` are one ([`Eval::alike`]), within one
    /// comparison that met the pairs of data values `met`, each with its
    /// sort. A pair met before is alike there. Either it is still being
    /// compared, as rows that hold a cycle of data values meet it before
    /// the data theory rules the cycle out, and each field read on the way
    /// back to it agreed, so reading further repeats those reads. Or it was
    /// found alike. A pair found unlike is none of them, and neither is one met
    /// since, which may rest on it: a member of a set unlike one of another is
    /// compared with the rest.
    fn alike_below(
        &self,
        sort: Sort,
        x: &Value,
        y: &Value,
        met: &mut Vec<(Sort, Value, Value)>,
    ) -> bool {
        todo!()
    }

    /// The value of the term, whole: a value of a data sort as its variant
    /// and its fields, through sets, sequences and maps.
    pub(crate) fn whole(&mut self, t: TermId) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The value `f` gives at the data value `of`: what `of` was made with
    /// where this evaluation made it, else the model's.
    fn read_of(&self, f: FnSym, of: &Value) -> Value {
        todo!()
    }

    /// The value of the application `t` of `head` to `fields`, which the
    /// model's table holds no row of: the value the model reads those fields
    /// of, else one of its own that reads as them.
    fn make(&mut self, t: TermId, head: MakeHead, fields: Vec<Value>) -> Result<Value, Unanswered> {
        todo!()
    }

    /// What a value of the data sort reads as in the model: its tag and the
    /// fields of its variant, each with its sort.
    fn fields(&self, data: &Data, of: &Value) -> Vec<(Sort, Value)> {
        todo!()
    }

    /// Whether the body holds with the value for the bound variable.
    pub(crate) fn holds_at(
        &mut self,
        var: TermId,
        at: Value,
        body: TermId,
    ) -> Result<bool, Unanswered> {
        todo!()
    }

    fn numbers(
        &mut self,
        vars: impl Iterator<Item = ArithVar>,
    ) -> Result<BTreeMap<ArithVar, Rational>, Unanswered> {
        todo!()
    }

    /// Whether a junction holds: an `or` (`any`) is true where a part is
    /// true, and an `and` false where a part is false. A part that never
    /// entered may not read, so its error is the junction's only where no
    /// other part decides it.
    fn junction(&mut self, parts: &[TermId], any: bool) -> Result<Value, Unanswered> {
        todo!()
    }

    /// Each term with no bound variable that this evaluation valued: the
    /// parts the values it gave rest on, past each case a choice did not
    /// pick and each part a junction's value did not wait for.
    pub(crate) fn valued(&self) -> impl Iterator<Item = TermId> + '_ {
        todo!()
    }

    /// The value of the term in the model, valued once for the members
    /// bound now however many terms read it.
    ///
    /// The errors but `OutOfRange` take a term this engine did not build.
    pub(crate) fn value(&mut self, t: TermId) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The value of the term, of the values of its parts.
    fn evaluate(&mut self, t: TermId) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The value of the application `t` of `head` at `args`: what the head
    /// gives of its own, else its table's, or a value of its sort no fact
    /// names.
    fn app(&mut self, t: TermId, head: Symbol, args: &[TermId]) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The value this evaluation gave the term, where it gave it one.
    fn known(&self, t: TermId) -> Option<Value> {
        todo!()
    }

    /// The value a head gives of its own at `args`: none where the
    /// application's value is its table's.
    fn applied(&mut self, head: Symbol, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        todo!()
    }

    /// The members of the set an operation makes of `args`.
    fn made_set(&mut self, op: SetOp, args: &[TermId]) -> Result<BTreeSet<Value>, Unanswered> {
        todo!()
    }

    /// What the sequence operation `op` gives as the store folds it, of the
    /// elements it reads: none where it reads a place no element is at.
    fn folded(&mut self, op: SeqOp, args: &[TermId]) -> Result<Option<Folded<Value>>, Unanswered> {
        todo!()
    }

    /// What the store folds of the elements, as a value: none where it
    /// folds none.
    fn fold(&mut self, op: SeqOp, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        todo!()
    }

    /// The sequence, the place and the element an operation puts there
    /// reads.
    fn put(&mut self, args: &[TermId]) -> Result<(Vec<Value>, i128, Value), Unanswered> {
        todo!()
    }

    /// The value an int's decimal text gives at the int's value in `args`:
    /// none for a digit, which its class's value stands for.
    fn decimal_applied(
        &mut self,
        head: DecimalHead,
        args: &[TermId],
    ) -> Result<Option<Value>, Unanswered> {
        todo!()
    }

    /// The value the sequence operation `op` gives of its own on `args`:
    /// none where the application's value is its table's.
    fn seq_applied(&mut self, op: SeqOp, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        todo!()
    }

    /// The value the map operation gives of its own on `args`: none where
    /// the application's value is its table's.
    fn map_applied(&mut self, op: MapOp, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        todo!()
    }

    /// The value the model holds for a term that has one of its own.
    fn held(&self, t: TermId) -> Value {
        todo!()
    }

    /// A value of the term's sort no fact names: an opaque value no
    /// question met is unlike every other.
    fn unknown(&self, t: TermId) -> Value {
        todo!()
    }

    /// The int a term is.
    fn int(&mut self, t: TermId) -> Result<i128, Unanswered> {
        todo!()
    }

    /// The value of a count.
    fn count(n: usize) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The values of the terms, in order.
    fn values(&mut self, terms: &[TermId]) -> Result<Vec<Value>, Unanswered> {
        todo!()
    }
}

/// The value a sum or a bound reads of a variable none was given.
fn at(values: &BTreeMap<ArithVar, Rational>, v: ArithVar) -> Rational {
    todo!()
}

/// Whether a value is in a made set, of whether it is in each operand.
struct Members;

impl Truths<bool> for Members {
    fn or(&mut self, a: bool, b: bool) -> bool {
        todo!()
    }

    fn and(&mut self, a: bool, b: bool) -> bool {
        todo!()
    }

    fn and_not(&mut self, a: bool, b: bool) -> bool {
        todo!()
    }
}

/// The most ints a range a model evaluates holds.
const MOST_RANGE: i128 = 4096;

#[cfg(test)]
mod tests {
    use super::{Eval, Valuation};
    use crate::store::data::Data;
    use crate::store::head::SetOp;
    use crate::store::sort::BoolS;
    use crate::store::sort::held::{AnySort, Sort};
    use crate::store::term::Store;
    use crate::store::value::Value;

    type S = Store<u8>;

    #[test]
    fn a_term_many_paths_reach_is_valued_once() {
        todo!()
    }

    #[test]
    fn a_term_read_under_each_binding_takes_its_member() {
        todo!()
    }

    #[test]
    fn two_values_whose_fields_reach_them_again_are_alike_where_the_other_fields_are() {
        todo!()
    }
}
