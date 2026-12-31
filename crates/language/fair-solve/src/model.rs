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
use crate::store::term::{Folded, Store, Telling, clamp};
use crate::store::value::Value;
use crate::theory::{Budget, HoldsTheory, TheorySet};

/// What a model is read from.
pub(crate) struct Sources<'a, K> {
    pub(crate) store: &'a Store<K>,
    pub(crate) tree: &'a QuestionTree,
    /// Whether the search holds the literal true.
    pub(crate) holds: &'a dyn Fn(Lit) -> bool,
    /// The question's terms, which a model makes true.
    pub(crate) question: &'a [TermId],
    /// What the question has left, of which a read takes the values it reads.
    pub(crate) budget: &'a Budget,
    /// What the caller computes.
    pub(crate) computes: &'a Computes<'a>,
}

/// The value the caller computes of a function at whole arguments, where it
/// computes one.
pub(crate) type Computes<'a> = dyn Fn(FnSym, &[Value]) -> Option<Value> + 'a;

/// A call of a function the caller computes whose value in the model is not
/// the one it computes, at whole arguments.
pub(crate) struct Wrong {
    app: TermId,
    f: FnSym,
    /// Each argument, with the value the model gives it.
    at: Vec<(TermId, Value)>,
    args: Vec<Value>,
    held: Value,
}

impl Wrong {
    /// The calls of `rows` whose value in `model` is wrong. One that gives a
    /// data value is left out, as the model has values of its own for those.
    fn among<K: Clone + Eq + Hash>(
        rows: &[Row],
        from: &Sources<'_, K>,
        model: &Valuation,
    ) -> Vec<Wrong> {
        let wrong = rows.iter().filter_map(|row| {
            let at = row.parts.iter().copied().zip(row.args.iter().cloned());
            let args: Vec<Value> = (at.clone())
                .map(|(part, held)| model.whole(from.store, held, from.store.sort(part)))
                .collect();
            let value = (from.computes)(row.f, &args)?;
            (!value.holds_data() && value != row.value).then(|| Wrong {
                app: row.app,
                f: row.f,
                at: at.collect(),
                args,
                held: row.value.clone(),
            })
        });
        wrong.collect()
    }

    pub(crate) fn app(&self) -> TermId {
        self.app
    }

    pub(crate) fn function(&self) -> FnSym {
        self.f
    }

    /// Each argument, with the value the model gives it.
    pub(crate) fn at(&self) -> impl Iterator<Item = (TermId, &Value)> {
        self.at.iter().map(|(part, value)| (*part, value))
    }
}

impl<K> Sources<'_, K> {
    /// Counts the value, and each value in it, as read.
    ///
    /// # Errors
    /// The question's models have read all they may.
    fn count(&self, value: &Value) -> Result<(), Unanswered> {
        self.budget.read(value.nodes());
        if self.budget.spent() {
            return Err(Unknown::limit(Limit::Search).into());
        }
        Ok(())
    }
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
    /// Every term, by a model that keeps all it owes and each instance stated
    /// of a law: for one who asks and takes no model for an answer.
    All,
}

impl Owing {
    /// Whether every term owes facts.
    const fn every(self) -> bool {
        match self {
            Owing::Read => false,
            Owing::Every | Owing::All => true,
        }
    }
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
        Reads {
            terms: HashSet::new(),
            owing: Owing::Read,
            holds: Ok(true),
        }
    }

    /// Whether the model owes facts of the term: whether the evaluation
    /// rests on its value, or every term owes them.
    pub(crate) fn term(&self, t: TermId) -> bool {
        self.owing.every() || self.terms.contains(&t)
    }

    /// Whether every term owes facts, as in main's search.
    pub(crate) fn every(&self) -> bool {
        self.owing.every()
    }

    /// Whether each term of the question, and each held definition that
    /// entered it, evaluates to true in the model.
    pub(crate) fn holds(&self) -> Result<bool, Unanswered> {
        self.holds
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
    tables: Tables,
    of: PhantomData<&'s ()>,
}

impl Model<'_> {
    /// Gives the variable `var` the value `value`.
    pub(crate) fn put(&mut self, var: TermId, value: Value) {
        self.atoms.insert(var, value);
    }
}

impl Model<'_> {
    /// Each atom term assigned a value in this model (including pure arithmetic
    /// terms that never entered the equality graph).
    pub(crate) fn atom_terms(&self) -> impl Iterator<Item = TermId> + '_ {
        self.atoms.keys().copied()
    }

    /// The data values a function that reads a field or a variant has a row
    /// at, by sort.
    fn read_data<K: Clone + Eq + Hash>(&self, store: &Store<K>) -> HashMap<Sort, BTreeSet<Value>> {
        let mut out: HashMap<Sort, BTreeSet<Value>> = HashMap::new();
        for (head, row) in self.tables.keys() {
            if let (Symbol::Fn(f), [of]) = (head.symbol(), &**row)
                && store.reads_data(f)
            {
                let sort = store.function(f).takes[0];
                out.entry(sort).or_default().insert(of.clone());
            }
        }
        out
    }

    /// The row of the function's table at the argument values.
    pub(crate) fn row(&self, f: FnSym, args: &[Value]) -> Option<Value> {
        self.at(Symbol::Fn(f).tabled()?, args)
    }

    /// The row of the head's table at the argument values.
    fn at(&self, head: Tabled, args: &[Value]) -> Option<Value> {
        self.tables.get(&(head, args.into())).cloned()
    }

    /// The value `f` gives at the argument values: its table's row, what it
    /// reads of a whole data value, or the value of its result sort no fact
    /// fixes.
    pub(crate) fn applied<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        f: FnSym,
        args: &[Value],
    ) -> Value {
        let of = store.function(f);
        let read = || match (&*of.takes, args) {
            (&[sort], [Value::Data(whole)]) => store.data(sort)?.read(f, whole),
            _ => None,
        };
        let known = self.row(f, args).or_else(read);
        known.unwrap_or_else(|| Value::default(of.result))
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
        Eval::new(store, self).whole(t)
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
        let row = |f: FnSym, at: &Value| self.applied(store, f, std::slice::from_ref(at));
        store.whole(value, sort, &row)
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
        let mut out = Valuation {
            atoms: atoms.iter().cloned().collect(),
            tables: HashMap::new(),
            of: PhantomData,
        };
        for (t, value) in applied {
            let app = store.app(*t)?;
            let mut eval = Eval::new(store, &out);
            let row: Vec<Value> = (app.args().iter())
                .map(|&a| eval.value(a))
                .collect::<Result<_, _>>()
                .ok()?;
            match out.tables.entry((app.head().tabled()?, row.into())) {
                std::collections::hash_map::Entry::Occupied(row) if row.get() != value => {
                    return None;
                }
                std::collections::hash_map::Entry::Occupied(_) => {}
                std::collections::hash_map::Entry::Vacant(new) => {
                    new.insert(value.clone());
                }
            }
        }
        Some(out)
    }
}

/// The value of each head at the arguments of a row.
type Tables = HashMap<(Tabled, Box<[Value]>), Value>;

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
    /// The calls read whose value is wrong, once the tables settle.
    wrong: Vec<Wrong>,
}

impl<K: Clone + Eq + Hash> Reader<'_, K> {
    /// Whether the search held the bool term true.
    fn truth(&self, t: TermId) -> bool {
        (self.from.tree.lits.get(&t)).is_some_and(|&lit| (self.from.holds)(lit))
    }

    pub(crate) fn store(&self) -> &Store<K> {
        self.from.store
    }

    /// Each term equality holds a class for.
    pub(crate) fn terms(&self) -> impl Iterator<Item = TermId> + '_ {
        self.from.tree.equality().terms()
    }

    /// The class equality holds the term in, where it holds one.
    pub(crate) fn class(&self, t: TermId) -> Option<usize> {
        let equality = self.from.tree.equality();
        Some(equality.class(equality.node_of(t)?))
    }

    /// The terms equality holds one value with `t`, `t` among them, in the
    /// order equality made their nodes.
    pub(crate) fn alike(&self, t: TermId) -> impl Iterator<Item = TermId> + '_ {
        let class = self.class(t).and_then(|c| self.classes.get(&c));
        let alone = class.is_none().then_some(t);
        class.into_iter().flatten().copied().chain(alone)
    }

    /// Whether equality holds the application or the membership true.
    pub(crate) fn holds(&self, t: TermId) -> bool {
        let equality: &Equality = self.from.tree.theories.theory();
        self.class(t) == Some(equality.class(equality.yes()))
    }

    /// What the evaluation of the question reads in the model.
    pub(crate) fn reads(&self) -> &Reads {
        &self.reads
    }

    /// The calls the evaluation of the question reads whose value is wrong.
    pub(crate) fn wrong(&self) -> &[Wrong] {
        &self.wrong
    }

    /// The evaluation of terms in `model`, where statements tell a wrong call:
    /// each call of a function the caller computes at the value it computes,
    /// but for the call `wrong`.
    pub(crate) fn computing<'a>(
        &'a self,
        model: &'a Model<'a>,
        wrong: Option<&'a Wrong>,
    ) -> Eval<'a, K> {
        let mut eval = Eval::new(self.from.store, model);
        let by_statement = self.from.store.telling >= Telling::ByStatement;
        eval.computes = by_statement.then_some((self.from.computes, wrong));
        eval
    }

    /// Whether equality holds the two terms one value.
    pub(crate) fn one(&self, t: TermId, u: TermId) -> bool {
        t == u || (self.class(t).is_some() && self.class(t) == self.class(u))
    }

    /// The number arithmetic gave the term, which it reads as one unknown.
    pub(crate) fn number(&self, t: TermId) -> Rational {
        let arith: &Arith = self.from.tree.theories.theory();
        let found = arith.value(ArithVar::of(t, self.from.store.sort(t)));
        found.unwrap_or_else(|| Rational::from(0))
    }

    /// The members the search holds in a set of the class of the set `t`.
    pub(crate) fn members(&self, t: TermId) -> BTreeSet<Value> {
        let members = self.class(t).and_then(|c| self.extents.get(&c));
        members.cloned().unwrap_or_default()
    }

    /// The applications with a table head and no free variable, by term.
    fn applied(&self) -> BTreeMap<TermId, (Tabled, &forms::App)> {
        let store = self.from.store;
        let mut applied = BTreeMap::new();
        for t in self.from.tree.equality().terms() {
            let entry = store.get(t);
            if let Node::App(app) = &entry.node
                && entry.free.is_empty()
                && let Some(head) = app.head().tabled()
                && !matches!(app.head(), Symbol::Fn(f) if store.seq_count_of(f).is_some())
            {
                applied.insert(t, (head, app));
            }
        }
        applied
    }

    /// Fills the tables of `out` with the row of each application.
    ///
    /// A row's arguments may read a row made after it, as two data values
    /// compared by their fields do, so the rows are read again over the
    /// whole table until none moves. Each row holds its term's value
    /// over arguments valued of those rows, so the tables a reading can
    /// give are finitely many, and one that never settles meets a table
    /// it gave before. The first reading takes each application at the
    /// value its term is held at, so rows under rows settle at once where
    /// no two conflict. Where they never settle, the conflicts of that
    /// reading are what the search is to rule out.
    fn settle(&self, out: &mut Valuation) -> Result<Settling, Unanswered> {
        let applied = self.applied();
        let mut at_first = None;
        let mut before = Vec::new();
        let mut held = HashMap::with_capacity(applied.len());
        for &t in applied.keys() {
            held.insert(t, Ok(self.held(t)?));
        }
        let mut first_values = Some(held);
        loop {
            let taken = first_values.take();
            let settles = taken.is_none();
            let mut eval = Eval::new(self.from.store, out);
            eval.closed = taken.unwrap_or_default();
            let (tables, computed, conflicts) = self.tables(&applied, &mut eval)?;
            if settles && tables == out.tables {
                return Ok(Settling {
                    computed,
                    conflicts,
                    settled: true,
                });
            }
            let at_first = at_first.get_or_insert(conflicts);
            if before.contains(&tables) {
                return Ok(Settling {
                    computed,
                    conflicts: std::mem::take(at_first),
                    settled: false,
                });
            }
            before.push(std::mem::replace(&mut out.tables, tables));
        }
    }

    /// The row of each application over arguments valued by `eval`, those of
    /// functions the caller computes, and the rows that two applications
    /// give two values.
    fn tables(
        &self,
        applied: &BTreeMap<TermId, (Tabled, &forms::App)>,
        eval: &mut Eval<'_, K>,
    ) -> Result<(Tables, Vec<Row>, Vec<Conflict>), Unanswered> {
        let (mut computed, mut conflicts) = (Vec::new(), Vec::new());
        let mut first: HashMap<(Tabled, Box<[Value]>), TermId> = HashMap::new();
        let mut tables = Tables::with_capacity(applied.len());
        for (&t, &(head, app)) in applied {
            let args = app.args();
            let row: Result<Box<[Value]>, Unanswered> =
                args.iter().map(|&a| eval.value(a)).collect();
            // A row that cannot be valued is left to the head's default.
            let Ok(row) = row else {
                continue;
            };
            row.iter().try_for_each(|value| self.from.count(value))?;
            let held = self.held(t)?;
            if let Symbol::Fn(f) = app.head()
                && self.from.store.computes(f)
            {
                computed.push(Row {
                    app: t,
                    f,
                    parts: args.into(),
                    args: row.clone(),
                    value: held.clone(),
                });
            }
            let key = (head, row);
            match first.get(&key) {
                Some(&u) if tables.get(&key) != Some(&held) => {
                    conflicts.push(Conflict { first: u, at: t });
                }
                Some(_) => {}
                None => {
                    tables.insert(key.clone(), held);
                    first.insert(key, t);
                }
            }
        }
        Ok((tables, computed, conflicts))
    }

    /// What the search and the theories hold the term to be, where it is a
    /// value they hold one for: a variable, an application, a member. A
    /// constant is its own value, a term a theory values has that value,
    /// and the search holds a value for every bool and finite term.
    pub(crate) fn held(&self, t: TermId) -> Result<Value, Unanswered> {
        let store = self.from.store;
        if let Some(constant) = store.constant(t) {
            return Ok(constant.value());
        }
        if let Some(value) = self.values.borrow().get(&t) {
            return value.clone();
        }
        if let Some(read) = self.from.tree.theories.read(self, t) {
            if let Ok(value) = &read {
                self.from.count(value)?;
            }
            self.values.borrow_mut().insert(t, read.clone());
            return read;
        }
        // The search alone holds a bool term no theory values, and a theory
        // values every term of another sort.
        if store.sort(t) == Sort::BOOL {
            Ok(Value::Bool(self.truth(t)))
        } else {
            Err(Defect::UNREAD.into())
        }
    }

    /// The members of each class of sets: the members the search holds in a
    /// set of the class. A member's value may read the members of sets of a
    /// later sort, as a map's reads its keys, so the extents are read again
    /// until no member's value changes: once for each set sort a value can
    /// hold, and once more.
    fn extents(&mut self) -> Result<(), Unanswered> {
        let store = self.from.store;
        let mut said: Vec<(usize, TermId, TermId)> = Vec::new();
        for t in self.terms() {
            if let Some(app) = store.app(t)
                && matches!(app.head(), Symbol::Member)
                && let &[member, set] = app.args()
                && let (true, Some((sort, _))) = (self.holds(t), store.member_sort(set))
            {
                said.push((sort.0, member, set));
            }
        }
        if said.is_empty() {
            return Ok(());
        }
        for _ in 0..=store.set_sorts() {
            let had = self.extents.clone();
            for at in 0..store.set_sorts() {
                let mut read: HashMap<usize, BTreeSet<Value>> = HashMap::new();
                for &(_, member, set) in said.iter().filter(|s| s.0 == at) {
                    let (value, class) = (self.held(member)?, self.class(set));
                    if let Some(class) = class {
                        read.entry(class).or_default().insert(value);
                    }
                }
                self.extents.extend(read);
                self.values.get_mut().clear();
            }
            if self.extents == had {
                break;
            }
        }
        Ok(())
    }

    /// The pairs of shared terms of one place, both read, that equality
    /// holds as one value and their own sort's theory as two, or the other
    /// way round: one pair for each class and each value past the first, so
    /// tying them leaves no two views of what the question reads.
    fn apart(&self) -> Result<Apart, Unanswered> {
        // The places in the order their first term was shared.
        let mut order: Vec<Place> = Vec::new();
        let mut places: HashMap<Place, BTreeMap<(usize, Value), TermId>> = HashMap::new();
        for &(place, t) in &self.from.tree.shared {
            if !self.reads.term(t) {
                continue;
            }
            if let Some(class) = self.class(t) {
                let first = places.entry(place).or_insert_with(|| {
                    order.push(place);
                    BTreeMap::new()
                });
                first.entry((class, self.held(t)?)).or_insert(t);
            }
        }
        let store = self.from.store;
        let mut out = Apart::default();
        for place @ &(head, slot, _) in &order {
            let Some(first) = places.get(place) else {
                continue;
            };
            // An argument of one value in two classes reads two rows.
            let argument = slot.is_argument();
            let read = !argument && matches!(head, Symbol::Fn(f) if store.reads_data(f));
            let mut of_class: HashMap<usize, TermId> = HashMap::new();
            let mut of_value: BTreeMap<&Value, TermId> = BTreeMap::new();
            for ((class, value), &t) in first {
                if let Some(&u) = of_class.get(class) {
                    if read { &mut out.read } else { &mut out.views }.push((u, t));
                }
                let values = if argument {
                    &mut out.views
                } else {
                    &mut out.values
                };
                values.extend(of_value.get(value).map(|&u| (u, t)));
                of_class.entry(*class).or_insert(t);
                of_value.entry(value).or_insert(t);
            }
        }
        Ok(out)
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
        let (store, tree) = (self.from.store, self.from.tree);
        let mut eval = Eval::new(store, model);
        let mut holds = Ok(true);
        let defined = (tree.entered.iter()).filter_map(|&app| store.held(app));
        // A law nothing else shows is true where each instance stated of it is.
        let laws: &crate::laws::Instances = tree.theories.theory();
        let asked = self.from.question.iter().copied();
        let kept = laws.kept(owing == Owing::All);
        for t in asked.chain(defined).chain(kept) {
            // Owing every term, only whether the question holds is read.
            if owing.every() && holds != Ok(true) {
                break;
            }
            let value = eval.of::<BoolS>(t);
            if holds == Ok(true) {
                holds = value;
            }
        }
        if owing.every() {
            return Reads {
                terms: HashSet::new(),
                owing,
                holds,
            };
        }
        let mut terms: HashSet<TermId> = eval.valued().collect();
        let rows = eval.looked.into_inner();
        let mut at = Eval::new(store, model);
        for t in self.terms() {
            if let Some(app) = store.app(t)
                && app.head().tabled().is_some()
                && let Ok(args) = (app.args().iter()).map(|&a| at.value(a)).collect()
                && rows.contains(&(app.head(), args))
            {
                terms.insert(t);
            }
        }
        // A closed instance of a term the evaluation valued under a binder,
        // at the members it bound, is read with it.
        let closed = (tree.leaves.values().copied()).chain(self.terms());
        let quantified: Vec<TermId> = closed
            .filter(|&t| {
                !terms.contains(&t)
                    && store.get(t).free.is_empty()
                    && matches!(store.get(t).node, Node::Every(_) | Node::Product(_))
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        for (open, bound) in &eval.binders {
            let mut memo: HashMap<(TermId, TermId), bool> = HashMap::new();
            for &t in &quantified {
                if !terms.contains(&t) && self.instance(&mut at, *open, t, bound, &mut memo) {
                    terms.insert(t);
                }
            }
        }
        let data_theory: &crate::data::DataTheory = tree.theories.theory();
        let extensional: Vec<crate::extensional::Alike> = data_theory.extensional_pairs().collect();
        let getter_apps = if extensional.is_empty() {
            HashMap::new()
        } else {
            self.data_getter_apps()
        };
        // A class of truth holds every application that holds, so a truth
        // is read by its own term alone.
        let mut classes: HashSet<usize> = HashSet::new();
        loop {
            let before = (terms.len(), classes.len());
            let valued = terms.iter().filter(|&&t| store.sort(t) != Sort::BOOL);
            classes.extend(valued.filter_map(|&t| self.class(t)));
            let read = |t: TermId| {
                terms.contains(&t)
                    || (store.sort(t) != Sort::BOOL
                        && self.class(t).is_some_and(|c| classes.contains(&c)))
            };
            let more: Vec<TermId> = self
                .terms()
                .flat_map(|t| self.read_with(t, &read))
                .collect();
            let split = if extensional.is_empty() {
                Vec::new()
            } else {
                self.read_extensional_fields(&extensional, &getter_apps, model, &read)
            };
            terms.extend(more);
            terms.extend(split);
            if (terms.len(), classes.len()) == before {
                break;
            }
        }
        let alike = |t: &TermId| self.class(*t).is_some_and(|c| classes.contains(&c));
        let more: Vec<TermId> = (self.terms())
            .filter(|t| store.sort(*t) != Sort::BOOL && alike(t))
            .collect();
        terms.extend(more);
        Reads {
            terms,
            owing,
            holds,
        }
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
        if open == closed {
            return true;
        }
        if let Some(&seen) = memo.get(&(open, closed)) {
            return seen;
        }
        // Once the work is spent each counts as read, which owes more, never less.
        self.from.budget.read(1);
        if self.from.budget.spent() {
            return true;
        }
        if let Some((_, value)) = bound.iter().rev().find(|(var, _)| *var == open) {
            let hit = at.value(closed).as_ref() == Ok(value);
            memo.insert((open, closed), hit);
            return hit;
        }
        let hit = match (
            &self.from.store.get(open).node,
            &self.from.store.get(closed).node,
        ) {
            (Node::Not(o), Node::Not(c)) => self.instance(at, o.of(), c.of(), bound, memo),
            (Node::And(o), Node::And(c)) => self.instances(at, o.parts(), c.parts(), bound, memo),
            (Node::Or(o), Node::Or(c)) => self.instances(at, o.parts(), c.parts(), bound, memo),
            (Node::Same(o), Node::Same(c)) => {
                let (o, c) = (o.sides(), c.sides());
                self.instances(at, &[o.0, o.1], &[c.0, c.1], bound, memo)
            }
            (Node::Product(o), Node::Product(c)) => {
                let (o, c) = (o.factors(), c.factors());
                self.instances(at, &[o.0, o.1], &[c.0, c.1], bound, memo)
            }
            (Node::Ite(o), Node::Ite(c)) => (o.parts().into_iter().zip(c.parts()))
                .all(|(o, c)| self.instance(at, o, c, bound, memo)),
            (Node::App(o), Node::App(c)) => {
                o.head() == c.head()
                    && o.args().len() == c.args().len()
                    && (o.args().iter().zip(c.args()))
                        .all(|(&o, &c)| self.instance(at, o, c, bound, memo))
            }
            (Node::Every(o), Node::Every(c)) => {
                o.var() == c.var()
                    && self.instance(at, o.set(), c.set(), bound, memo)
                    && self.instance(at, o.body(), c.body(), bound, memo)
            }
            // Bounds and sums of a member fold its value in, so a part of
            // one kind reads as one: reading more owes more, never less.
            (o, c) => std::mem::discriminant(o) == std::mem::discriminant(c),
        };
        memo.insert((open, closed), hit);
        hit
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
        open.len() == closed.len()
            && (closed.iter()).all(|&c| open.iter().any(|&o| self.instance(at, o, c, bound, memo)))
    }

    fn data_getter_apps(&self) -> HashMap<(FnSym, TermId), TermId> {
        let store = self.from.store;
        self.terms()
            .filter_map(|t| {
                let app = store.app(t)?;
                if let (Symbol::Fn(f), &[arg]) = (app.head(), app.args())
                    && store.reads_data(f)
                {
                    Some(((f, arg), t))
                } else {
                    None
                }
            })
            .collect()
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
        let store = self.from.store;
        let mut out = Vec::new();
        for &crate::extensional::Alike(a, b) in extensional {
            if !read(a) || !read(b) || self.class(a) == self.class(b) {
                continue;
            }
            let Some(data) = store.data(store.sort(a)) else {
                continue;
            };
            if let Some(tag) = data.tag()
                && let (Some(&ta), Some(&tb)) =
                    (getter_apps.get(&(tag, a)), getter_apps.get(&(tag, b)))
                && self.class(ta) != self.class(tb)
            {
                out.push(ta);
                out.push(tb);
            }
            let Ok(val_a) = self.held(a) else {
                continue;
            };
            let tag_val = data
                .tag()
                .map(|tag| model.applied(store, tag, std::slice::from_ref(&val_a)));
            let Some(place) = data.place(tag_val.as_ref()) else {
                continue;
            };
            for &field in &data.variants()[place] {
                if let (Some(&fa), Some(&fb)) =
                    (getter_apps.get(&(field, a)), getter_apps.get(&(field, b)))
                    && self.class(fa) != self.class(fb)
                {
                    out.push(fa);
                    out.push(fb);
                }
            }
        }
        out
    }

    /// The terms read with the application `t` where `read` holds of what
    /// they make: a member held of a read set, an element within a read
    /// sequence's length or its length, a read map's keys or a value
    /// under one of them; and the operands of a read value an operation
    /// makes of them.
    fn read_with(&self, t: TermId, read: &impl Fn(TermId) -> bool) -> Vec<TermId> {
        let Some(app) = self.from.store.app(t) else {
            return Vec::new();
        };
        let args = app.args();
        let within = |whole: TermId, part: TermId| -> bool {
            let (Ok(whole), Ok(part)) = (self.held(whole), self.held(part)) else {
                return false;
            };
            match whole {
                Value::Seq(elements) => (part.as_int())
                    .is_some_and(|at| usize::try_from(at).is_ok_and(|at| at < elements.len())),
                Value::Map(pairs) => pairs.contains_key(&part),
                _ => false,
            }
        };
        let mut out = match (app.head(), args) {
            (Symbol::Member, &[member, set]) if read(set) && self.holds(t) => vec![member],
            (Symbol::Seq(head), &[seq, ..]) if read(seq) => match head.op {
                SeqOp::At if within(seq, args[1]) => vec![t],
                SeqOp::Length => vec![t],
                _ => Vec::new(),
            },
            (Symbol::Map(head), &[map, ..]) if read(map) => match head.op {
                MapOp::Get if within(map, args[1]) => vec![t],
                MapOp::Keys(_) => vec![t],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let made = match app.head() {
            Symbol::Member | Symbol::Size | Symbol::Set(_) | Symbol::Make(_) => true,
            Symbol::Seq(head) => head.op != SeqOp::At,
            Symbol::Map(head) => matches!(head.op, MapOp::Keys(_)),
            Symbol::Decimal(head) => matches!(head.op, DecimalOp::Text),
            Symbol::Fn(f) => self.from.store.seq_count_of(f).is_some(),
        };
        if made && read(t) {
            out.extend(args);
        }
        out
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

impl Conflict {
    /// What the search is to tie: the arguments that differ, and the
    /// applications themselves.
    fn ties<K: Clone + Eq + Hash>(&self, store: &Store<K>) -> Vec<(TermId, TermId)> {
        let (Some(one), Some(other)) = (store.app(self.first), store.app(self.at)) else {
            return Vec::new();
        };
        let args = one.args().iter().copied().zip(other.args().iter().copied());
        args.filter(|(x, y)| x != y)
            .chain([(self.first, self.at)])
            .collect()
    }
}

/// What a reading of the tables came to.
struct Settling {
    /// Each application of a function the caller computes.
    computed: Vec<Row>,
    /// The rows given two values: those of the last reading where the tables
    /// settled, and those of the first where they did not.
    conflicts: Vec<Conflict>,
    settled: bool,
}

/// The pairs of terms a model holds in two views.
#[derive(Default)]
pub(crate) struct Apart {
    /// Reads of a field or the variant of one data value that equality
    /// holds one value and their sort's theory two. The model's table holds
    /// one of them, so what the data theory states of the other may fail
    /// in it, and the model is none. So it is with what keeps the rows of
    /// the tables from settling.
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
        let mut reader = Reader {
            from,
            extents: HashMap::new(),
            values: RefCell::default(),
            classes: HashMap::new(),
            reads: Reads::none(),
            wrong: Vec::new(),
        };
        for t in from.tree.equality().terms() {
            if let Some(class) = reader.class(t) {
                reader.classes.entry(class).or_default().push(t);
            }
        }
        reader.extents()?;
        let mut out = Valuation {
            atoms: HashMap::new(),
            tables: HashMap::new(),
            of: PhantomData,
        };
        for &t in &from.tree.atoms {
            out.atoms.insert(t, reader.held(t)?);
        }
        let Settling {
            mut computed,
            conflicts,
            settled,
        } = reader.settle(&mut out)?;
        reader.reads = reader.read_by(&out, owing);
        let mut apart = reader.apart()?;
        let reads = &reader.reads;
        if settled {
            let of_read = |one: &Conflict| reads.term(one.first) && reads.term(one.at);
            let read = conflicts.into_iter().filter(of_read);
            apart
                .views
                .extend(read.flat_map(|one| one.ties(from.store)));
        } else if conflicts.is_empty() {
            return Err(Unknown::CIRCULAR.into());
        } else {
            let ties = conflicts.into_iter().flat_map(|one| one.ties(from.store));
            apart.read.extend(ties);
        }
        computed.retain(|row| reads.term(row.app));
        if from.store.telling >= Telling::ByStatement {
            reader.wrong = Wrong::among(&computed, from, &out);
        }
        let differs = (from.tree.theories).differs(from.store, &reader, &out)?;
        from.budget.read(from.store.valued.take());
        Ok(Read {
            apart,
            computed,
            differs,
            model: out,
            reads: reader.reads,
        })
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
    /// What gives each call of a computed function its value, but for the
    /// one call read as the model holds it. The model's table where none.
    computes: Option<(&'a Computes<'a>, Option<&'a Wrong>)>,
    /// How many terms this evaluation valued.
    #[cfg(test)]
    evaluations: usize,
}

impl<'a, K: Clone + Eq + Hash> Eval<'a, K> {
    pub(crate) fn new(store: &'a Store<K>, model: &'a Model<'a>) -> Eval<'a, K> {
        Eval {
            store,
            model,
            bound: Vec::new(),
            closed: HashMap::new(),
            open: Vec::new(),
            looked: RefCell::new(HashSet::new()),
            binders: Vec::new(),
            made: HashMap::new(),
            read: OnceCell::new(),
            computes: None,
            #[cfg(test)]
            evaluations: 0,
        }
    }

    /// Index of the innermost active binding frame that binds a free variable
    /// of `t`, or `None` when no active frame binds any free variable of `t`.
    fn open_frame(&self, t: TermId) -> Option<usize> {
        let free = &self.store.get(t).free;
        self.open
            .iter()
            .rposition(|frame| frame.var.is_some_and(|o| free.contains(&o)))
    }

    /// The value of the term, as the sort `S` holds one.
    pub(crate) fn of<S: SortTag>(&mut self, t: TermId) -> Result<S::Value, Unanswered> {
        <S as SortKind>::value(self.value(t)?).ok_or(Defect::UNREAD.into())
    }

    /// Whether two values of `sort` are one: equal, or of a data sort with
    /// one variant and each field of it alike, however far down.
    pub(crate) fn alike(&self, sort: Sort, x: &Value, y: &Value) -> bool {
        self.alike_below(sort, x, y, &mut Vec::new())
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
        if x == y {
            return true;
        }
        match (sort.0, x, y) {
            (SortForm::Seq(seq), Value::Seq(xs), Value::Seq(ys)) => {
                let elem = self.store.element_of(seq);
                xs.len() == ys.len()
                    && (xs.iter().zip(ys))
                        .all(|(one, other)| self.alike_below(elem, one, other, met))
            }
            (SortForm::Set(set), Value::Set(xs), Value::Set(ys)) => {
                let elem = self.store.member_of(set);
                xs.iter().all(|one| {
                    ys.iter()
                        .any(|other| self.alike_below(elem, one, other, met))
                }) && ys
                    .iter()
                    .all(|other| xs.iter().any(|one| self.alike_below(elem, one, other, met)))
            }
            (SortForm::Map(map), Value::Map(xs), Value::Map(ys)) => {
                let (key_s, val_s) = self.store.entries_of(map);
                let mut has_match = |k1: &Value, v1: &Value, other: &BTreeMap<Value, Value>| {
                    other.iter().any(|(k2, v2)| {
                        self.alike_below(key_s, k1, k2, met) && self.alike_below(val_s, v1, v2, met)
                    })
                };
                xs.iter().all(|(k, v)| has_match(k, v, ys))
                    && ys.iter().all(|(k, v)| has_match(k, v, xs))
            }
            _ => {
                let Some(data) = self.store.data(sort) else {
                    return false;
                };
                let pair = (sort, x.clone(), y.clone());
                if met.contains(&pair) {
                    return true;
                }
                let since = met.len();
                met.push(pair);
                let (at_x, at_y) = (self.fields(data, x), self.fields(data, y));
                let alike = at_x.len() == at_y.len()
                    && (at_x.iter().zip(&at_y))
                        .all(|((sort, one), (_, other))| self.alike_below(*sort, one, other, met));
                if !alike {
                    met.truncate(since);
                }
                alike
            }
        }
    }

    /// The value of the term, whole: a value of a data sort as its variant
    /// and its fields, through sets, sequences and maps.
    pub(crate) fn whole(&mut self, t: TermId) -> Result<Value, Unanswered> {
        let held = self.value(t)?;
        let sort = self.store.sort(t);
        Ok((self.store).whole(held, sort, &|f, at| self.read_of(f, at)))
    }

    /// The value `f` gives at the data value `of`: what `of` was made with
    /// where this evaluation made it, else the model's.
    fn read_of(&self, f: FnSym, of: &Value) -> Value {
        let made = self.made.get(&(f, of.clone())).cloned();
        made.unwrap_or_else(|| (self.model).applied(self.store, f, std::slice::from_ref(of)))
    }

    /// The value of the application `t` of `head` to `fields`, which the
    /// model's table holds no row of: the value the model reads those fields
    /// of, else one of its own that reads as them.
    fn make(&mut self, t: TermId, head: MakeHead, fields: Vec<Value>) -> Result<Value, Unanswered> {
        let sort = Sort::from(head.sort);
        let data = self.store.data(sort).ok_or(Defect::UNREAD)?;
        let reads = (data.fields_of(head.place, fields.len())).ok_or(Defect::UNREAD)?;
        let value = self.unknown(t);
        if let Some((tag, at)) = data.tagged(head.place) {
            self.made.insert((tag, value.clone()), at);
        }
        for (&read, field) in reads.iter().zip(fields) {
            self.made.insert((read, value.clone()), field);
        }
        let read = self.read.get_or_init(|| self.model.read_data(self.store));
        let known = read.get(&sort).into_iter().flatten();
        let one = known.clone().find(|one| self.alike(sort, one, &value));
        Ok(one.cloned().unwrap_or(value))
    }

    /// What a value of the data sort reads as in the model: its tag and the
    /// fields of its variant, each with its sort.
    fn fields(&self, data: &Data, of: &Value) -> Vec<(Sort, Value)> {
        let row = |f: FnSym| {
            (self.looked.borrow_mut()).insert((Symbol::Fn(f), Box::from([of.clone()])));
            self.read_of(f, of)
        };
        (data.reading(row).each())
            .map(|(f, value)| (self.store.function(f).result, value))
            .collect()
    }

    /// Whether the body holds with the value for the bound variable.
    pub(crate) fn holds_at(
        &mut self,
        var: TermId,
        at: Value,
        body: TermId,
    ) -> Result<bool, Unanswered> {
        self.holds_where(&[(var, at)], body)
    }

    /// Whether this evaluation read a call of a function the caller computes
    /// that the model has no row for.
    pub(crate) fn reads_new_call(&self) -> bool {
        (self.looked.borrow().iter()).any(|(head, row)| {
            matches!(head, Symbol::Fn(f) if self.store.computes(*f))
                && (head.tabled()).is_some_and(|head| self.model.at(head, row).is_none())
        })
    }

    /// Whether this evaluation read a call that the model has no row for, so
    /// what it read there is no value the search gave.
    pub(crate) fn reads_untold_call(&self) -> bool {
        (self.looked.borrow().iter()).any(|(head, row)| {
            matches!(head, Symbol::Fn(_))
                && (head.tabled()).is_some_and(|head| self.model.at(head, row).is_none())
        })
    }

    /// Whether the body holds with each value for its bound variable.
    pub(crate) fn holds_where(
        &mut self,
        at: &[(TermId, Value)],
        body: TermId,
    ) -> Result<bool, Unanswered> {
        let (bound, open) = (self.bound.len(), self.open.len());
        for (var, value) in at {
            self.bound.push((*var, value.clone()));
            self.open.push(OpenFrame {
                var: self.store.get(*var).free.first().copied(),
                values: HashMap::new(),
            });
        }
        let holds = self.of::<BoolS>(body);
        self.open.truncate(open);
        self.bound.truncate(bound);
        holds
    }

    fn numbers(
        &mut self,
        vars: impl Iterator<Item = ArithVar>,
    ) -> Result<BTreeMap<ArithVar, Rational>, Unanswered> {
        vars.map(|v| Ok((v, self.of::<RatS>(v.id)?))).collect()
    }

    /// Whether a junction holds: an `or` (`any`) is true where a part is
    /// true, and an `and` false where a part is false. A part that never
    /// entered may not read, so its error is the junction's only where no
    /// other part decides it.
    fn junction(&mut self, parts: &[TermId], any: bool) -> Result<Value, Unanswered> {
        let mut failed = None;
        for &p in parts {
            match self.of::<BoolS>(p) {
                Ok(held) if held == any => return Ok(Value::Bool(any)),
                Ok(_) => {}
                Err(why) => {
                    failed.get_or_insert(why);
                }
            }
        }
        match failed {
            Some(why) => Err(why),
            None => Ok(Value::Bool(!any)),
        }
    }

    /// Each term with no bound variable that this evaluation valued: the
    /// parts the values it gave rest on, past each case a choice did not
    /// pick and each part a junction's value did not wait for.
    pub(crate) fn valued(&self) -> impl Iterator<Item = TermId> + '_ {
        self.closed.keys().copied()
    }

    /// The value of the term in the model, valued once for the members
    /// bound now however many terms read it.
    ///
    /// The errors but `OutOfRange` take a term this engine did not build.
    pub(crate) fn value(&mut self, t: TermId) -> Result<Value, Unanswered> {
        let closed = self.store.get(t).free.is_empty();
        if closed {
            if let Some(known) = self.closed.get(&t) {
                return known.clone();
            }
        } else if let Some(frame) = self.open_frame(t)
            && let Some(slot) = self.open.get(frame)
            && let Some(known) = slot.values.get(&t)
        {
            return known.clone();
        }
        #[cfg(test)]
        {
            self.evaluations += 1;
        }
        if !closed && matches!(self.store.get(t).node, Node::Every(_) | Node::Product(_)) {
            self.binders.push((t, self.bound.clone()));
        }
        let valued = &self.store.valued;
        valued.set(valued.get().saturating_add(1));
        let value = self.evaluate(t);
        if closed {
            self.closed.insert(t, value.clone());
        } else if let Some(frame) = self.open_frame(t)
            && let Some(slot) = self.open.get_mut(frame)
        {
            slot.values.insert(t, value.clone());
        }
        value
    }

    /// The value of the term, of the values of its parts.
    fn evaluate(&mut self, t: TermId) -> Result<Value, Unanswered> {
        let store = self.store;
        match &store.get(t).node {
            Node::Constant(form) => Ok(form.constant().value()),
            Node::Own(_) => Ok(self.held(t)),
            Node::Local(_) => {
                let bound = self.bound.iter().rev().find(|b| b.0 == t);
                bound.map(|b| b.1.clone()).ok_or(Defect::UNREAD.into())
            }
            Node::Not(form) => Ok(Value::Bool(!self.of::<BoolS>(form.of())?)),
            Node::And(form) => self.junction(form.parts(), false),
            Node::Or(form) => self.junction(form.parts(), true),
            Node::Sum(form) => {
                let sum = form.sum();
                let values = self.numbers(sum.terms().map(|(v, _)| v))?;
                Ok(Value::Num(sum.value(|v| at(&values, v))?))
            }
            Node::Product(form) => {
                let (a, b) = form.factors();
                let (a, b) = (self.of::<RatS>(a)?, self.of::<RatS>(b)?);
                Ok(Value::Num(a.checked_mul(b)?))
            }
            Node::AtMost(form) => {
                let holds = &form.sides().holds;
                let values = self.numbers(holds.vars())?;
                Ok(Value::Bool(holds.holds(|v| at(&values, v))?))
            }
            Node::Within(gaps) => {
                let held = gaps.said(true);
                let [earlier, later] = held.points();
                let (at_earlier, at_later) = (self.of::<TimeS>(earlier)?, self.of::<TimeS>(later)?);
                let at = |t| Ok(if t == earlier { at_earlier } else { at_later });
                Ok(Value::Bool(held.holds(at)?))
            }
            Node::Same(form) => {
                let (a, b) = form.sides();
                let (left, right) = (self.value(a)?, self.value(b)?);
                let sort = self.store.sort(a);
                Ok(Value::Bool(self.alike(sort, &left, &right)))
            }
            Node::Ite(form) => {
                let [cond, then, other] = form.parts();
                let picked = if self.of::<BoolS>(cond)? { then } else { other };
                self.value(picked)
            }
            // An application whose head gives no value of its own at its
            // arguments has its table's, or a value of its sort no fact
            // names.
            Node::App(form) => {
                let (head, args) = (form.head(), form.args());
                let value = self.app(t, head, args);
                // The row of its head's table it reads, whether the head
                // gives its value of its own there or the table does.
                let row: Option<Box<[Value]>> = args.iter().map(|&a| self.known(a)).collect();
                if let (Some(_), Some(row)) = (head.tabled(), row) {
                    self.looked.borrow_mut().insert((head, row));
                }
                value
            }
            Node::Every(form) => {
                let mut failed = None;
                for member in self.of::<SetS>(form.set())? {
                    match self.holds_at(form.var(), member, form.body()) {
                        Ok(false) => return Ok(Value::Bool(false)),
                        Ok(true) => {}
                        Err(why) => {
                            failed.get_or_insert(why);
                        }
                    }
                }
                match failed {
                    Some(why) => Err(why),
                    None => Ok(Value::Bool(true)),
                }
            }
            // A law holds at every value: the search met only its instances.
            Node::Forall(_) => Ok(Value::Bool(true)),
        }
    }

    /// The value of the application `t` of `head` at `args`: what the head
    /// gives of its own, else its table's, or a value of its sort no fact
    /// names.
    fn app(&mut self, t: TermId, head: Symbol, args: &[TermId]) -> Result<Value, Unanswered> {
        if let Some(value) = self.applied(head, args)? {
            return Ok(value);
        }
        // A digit has the value its class holds.
        if matches!(head, Symbol::Decimal(_)) {
            return Ok(self.held(t));
        }
        let row = self.values(args)?;
        if let Symbol::Fn(f) = head
            && let Some(value) = self.computed(f, args, &row)
        {
            return Ok(value);
        }
        if let Some(known) = self.model.at(head.tabled().ok_or(Defect::UNREAD)?, &row) {
            return Ok(known);
        }
        match (head, row.as_slice()) {
            (Symbol::Make(head), _) => self.make(t, head, row),
            // As the value it is a part of is compared, so that one made of it is that one.
            (Symbol::Fn(f), [of]) if self.store.reads_data(f) => Ok(self.read_of(f, of)),
            (Symbol::Fn(f), [of]) => {
                let made = self.made.get(&(f, of.clone())).cloned();
                Ok(made.unwrap_or_else(|| self.unknown(t)))
            }
            _ => Ok(self.unknown(t)),
        }
    }

    /// The value the caller computes of `f` at `row`, the values of `args`,
    /// where this evaluation reads it. The model holds no value of its own
    /// that a data value inside it is.
    fn computed(&self, f: FnSym, args: &[TermId], row: &[Value]) -> Option<Value> {
        let (computes, wrong) = self.computes.filter(|_| self.store.computes(f))?;
        let whole: Vec<Value> = (args.iter().zip(row))
            .map(|(&arg, held)| {
                let sort = self.store.sort(arg);
                (self.store).whole(held.clone(), sort, &|f, at| self.read_of(f, at))
            })
            .collect();
        match wrong.filter(|wrong| wrong.f == f && wrong.args == whole) {
            Some(wrong) => Some(wrong.held.clone()),
            None => computes(f, &whole).filter(|value| !value.holds_data()),
        }
    }

    /// The value this evaluation gave the term, where it gave it one.
    fn known(&self, t: TermId) -> Option<Value> {
        if self.store.get(t).free.is_empty() {
            self.closed.get(&t)?.clone().ok()
        } else {
            let frame = self.open_frame(t)?;
            self.open.get(frame)?.values.get(&t)?.clone().ok()
        }
    }

    /// The value a head gives of its own at `args`: none where the
    /// application's value is its table's.
    fn applied(&mut self, head: Symbol, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        match head {
            // A function's value is its table's, except registered sequence
            // element counts which evaluate directly from the sequence's items.
            Symbol::Fn(f) => {
                if let Some(count) = self.store.seq_count_of(f) {
                    let &[seq] = args else {
                        return Err(Defect::UNREAD.into());
                    };
                    let items = self.of::<SeqS>(seq)?;
                    let mut matched = 0usize;
                    for item in items {
                        if self.holds_at(count.var, item, count.pred)? {
                            matched += 1;
                        }
                    }
                    return Self::count(matched).map(Some);
                }
                Ok(None)
            }
            Symbol::Make(_) => Ok(None),
            Symbol::Member => {
                let &[member, set] = args else {
                    return Err(Defect::UNREAD.into());
                };
                let member = self.value(member)?;
                Ok(Some(Value::Bool(self.of::<SetS>(set)?.contains(&member))))
            }
            Symbol::Size => {
                let &[set] = args else {
                    return Err(Defect::UNREAD.into());
                };
                Self::count(self.of::<SetS>(set)?.len()).map(Some)
            }
            Symbol::Set(op) => Ok(Some(Value::Set(self.made_set(op, args)?))),
            Symbol::Seq(head) => self.seq_applied(head.op, args),
            Symbol::Decimal(head) => self.decimal_applied(head, args),
            Symbol::Map(head) => self.map_applied(head.op, args),
        }
    }

    /// The members of the set an operation makes of `args`.
    fn made_set(&mut self, op: SetOp, args: &[TermId]) -> Result<BTreeSet<Value>, Unanswered> {
        match op {
            SetOp::Combined(how) => {
                let (a, b) = (self.of::<SetS>(args[0])?, self.of::<SetS>(args[1])?);
                let either = a.union(&b);
                let held =
                    either.filter(|v| how.holds(a.contains(*v), b.contains(*v), &mut Members));
                Ok(held.cloned().collect())
            }
            SetOp::Listed(_) => Ok(self.values(args)?.into_iter().collect()),
            SetOp::Range(_) => {
                let (from, to) = (self.int(args[0])?, self.int(args[1])?);
                let count = to.saturating_sub(from).saturating_add(1);
                if count > MOST_RANGE {
                    return Err(Unknown::limit(Limit::Range).into());
                }
                Ok((from..=to).map(Value::int).collect())
            }
        }
    }

    /// What the sequence operation `op` gives as the store folds it, of the
    /// elements it reads: none where it reads a place no element is at.
    fn folded(&mut self, op: SeqOp, args: &[TermId]) -> Result<Option<Folded<Value>>, Unanswered> {
        let a = self.of::<SeqS>(args[0])?;
        let place = if op.reads_place() {
            Some(self.int(args[1])?)
        } else {
            None
        };
        let other = if op.reads_second() {
            Some(self.of::<SeqS>(args[1])?)
        } else {
            None
        };
        Ok(op.folded(&a, (place, other.as_deref())))
    }

    /// What the store folds of the elements, as a value: none where it
    /// folds none.
    fn fold(&mut self, op: SeqOp, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        let Some(folded) = self.folded(op, args)? else {
            return Ok(None);
        };
        Ok(Some(match folded {
            Folded::Elements(each) => Value::Seq(each),
            Folded::Element(one) => one,
            Folded::Length(count) => Self::count(count)?,
            Folded::Members(_, each) => Value::Set(each.into_iter().collect()),
        }))
    }

    /// The sequence, the place and the element an operation puts there
    /// reads.
    fn put(&mut self, args: &[TermId]) -> Result<(Vec<Value>, i128, Value), Unanswered> {
        let (a, i) = (self.of::<SeqS>(args[0])?, self.int(args[1])?);
        Ok((a, i, self.value(args[2])?))
    }

    /// The value an int's decimal text gives at the int's value in `args`:
    /// none for a digit, which its class's value stands for.
    fn decimal_applied(
        &mut self,
        head: DecimalHead,
        args: &[TermId],
    ) -> Result<Option<Value>, Unanswered> {
        match head.op {
            DecimalOp::Text => {
                let n = self.int(args[0])?;
                Ok(Some(Value::Seq(
                    n.to_string().chars().map(Value::Char).collect(),
                )))
            }
            DecimalOp::Read => {
                let text = self.of::<SeqS>(args[0])?.into_iter();
                let text: Option<String> = text
                    .map(|one| match one {
                        Value::Char(c) => Some(c),
                        _ => None,
                    })
                    .collect();
                let n = text.and_then(|text| {
                    let n: i128 = text.parse().ok()?;
                    (n.to_string() == text).then_some(n)
                });
                Ok(n.map(Value::int))
            }
            DecimalOp::Digit(_) => Ok(None),
        }
    }

    /// The value the sequence operation `op` gives of its own on `args`:
    /// none where the application's value is its table's.
    fn seq_applied(&mut self, op: SeqOp, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        match op {
            SeqOp::Listed => Ok(Some(Value::Seq(self.values(args)?))),
            // What the store folds of the elements they read, where it folds
            // them, and else their table's: an element past a sequence's
            // end. Joining, taking and dropping are the same.
            SeqOp::Length
            | SeqOp::At
            | SeqOp::Members(_)
            | SeqOp::Moves(Moving::Join | Moving::Take | Moving::Drop) => self.fold(op, args),
            SeqOp::Moves(Moving::Replace) => {
                let (mut a, i, x) = self.put(args)?;
                if let Some(slot) = usize::try_from(i).ok().and_then(|i| a.get_mut(i)) {
                    *slot = x;
                }
                Ok(Some(Value::Seq(a)))
            }
            SeqOp::Moves(Moving::Insert) => {
                let (mut a, i, x) = self.put(args)?;
                a.insert(clamp(i, a.len()), x);
                Ok(Some(Value::Seq(a)))
            }
            SeqOp::Moves(Moving::Singly(_)) => {
                let each = self.of::<SeqS>(args[0])?.into_iter();
                let each = each.map(|x| Value::Seq(vec![x]));
                Ok(Some(Value::Seq(each.collect())))
            }
            SeqOp::Index => {
                let a = self.of::<SeqS>(args[0])?;
                let x = self.value(args[1])?;
                let at = a.iter().position(|one| *one == x);
                Ok(Some(Value::int(
                    at.map_or(Ok(-1), i128::try_from)
                        .map_err(|_| Unknown::limit(Limit::Range))?,
                )))
            }
            SeqOp::LastIndex => {
                let a = self.of::<SeqS>(args[0])?;
                let x = self.value(args[1])?;
                let at = a.iter().rposition(|one| *one == x);
                Ok(Some(Value::int(
                    at.map_or(Ok(-1), i128::try_from)
                        .map_err(|_| Unknown::limit(Limit::Range))?,
                )))
            }
            SeqOp::TrimEnd => {
                let mut a = self.of::<SeqS>(args[0])?;
                let x = self.value(args[1])?;
                while a.last() == Some(&x) {
                    a.pop();
                }
                Ok(Some(Value::Seq(a)))
            }
            SeqOp::Contains => {
                let (a, b) = (self.of::<SeqS>(args[0])?, self.of::<SeqS>(args[1])?);
                Ok(Some(Value::Bool(
                    b.is_empty() || a.windows(b.len()).any(|w| w == &b[..]),
                )))
            }
            SeqOp::Flatten(_) => {
                let outer = self.of::<SeqS>(args[0])?;
                let mut out = Vec::new();
                for item in outer {
                    let Value::Seq(inner) = item else {
                        return Err(Defect::UNREAD.into());
                    };
                    out.extend(inner);
                }
                Ok(Some(Value::Seq(out)))
            }
        }
    }

    /// The value the map operation gives of its own on `args`: none where
    /// the application's value is its table's.
    fn map_applied(&mut self, op: MapOp, args: &[TermId]) -> Result<Option<Value>, Unanswered> {
        match op {
            MapOp::Empty => Ok(Some(Value::Map(BTreeMap::new()))),
            MapOp::Keys(_) => {
                let map = self.of::<MapS>(args[0])?;
                Ok(Some(Value::Set(map.into_keys().collect())))
            }
            // A key the map has no value under is its table's.
            MapOp::Get => {
                let (map, key) = (self.of::<MapS>(args[0])?, self.value(args[1])?);
                Ok(map.get(&key).cloned())
            }
        }
    }

    /// The value the model holds for a term that has one of its own.
    fn held(&self, t: TermId) -> Value {
        let known = self.model.atoms.get(&t).cloned();
        known.unwrap_or_else(|| self.unknown(t))
    }

    /// A value of the term's sort no fact names: an opaque value no
    /// question met is unlike every other.
    fn unknown(&self, t: TermId) -> Value {
        Value::unknown(self.store.sort(t), t)
    }

    /// The int a term is.
    fn int(&mut self, t: TermId) -> Result<i128, Unanswered> {
        self.value(t)?.as_int().ok_or(Defect::UNREAD.into())
    }

    /// The value of a count.
    fn count(n: usize) -> Result<Value, Unanswered> {
        Ok(Value::int(
            i128::try_from(n).map_err(|_| Unknown::limit(Limit::Range))?,
        ))
    }

    /// The values of the terms, in order.
    fn values(&mut self, terms: &[TermId]) -> Result<Vec<Value>, Unanswered> {
        terms.iter().map(|&x| self.value(x)).collect()
    }
}

/// The value a sum or a bound reads of a variable none was given.
fn at(values: &BTreeMap<ArithVar, Rational>, v: ArithVar) -> Rational {
    values.get(&v).copied().unwrap_or_else(|| Rational::from(0))
}

/// Whether a value is in a made set, of whether it is in each operand.
struct Members;

impl Truths<bool> for Members {
    fn or(&mut self, a: bool, b: bool) -> bool {
        a || b
    }

    fn and(&mut self, a: bool, b: bool) -> bool {
        a && b
    }

    fn and_not(&mut self, a: bool, b: bool) -> bool {
        a && !b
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
        const FIELDS: usize = 3;
        const LINKS: usize = 6;
        let mut store = S::new();
        let sort = AnySort::new(store.fresh_sort());
        let fields: Vec<_> = (0..FIELDS)
            .map(|_| {
                let family = store.family();
                store.function_at(family, &[Sort::from(sort)], Sort::from(sort))
            })
            .collect();
        store.declare(sort, Data::Record(fields.clone())).unwrap();
        // Each link is made of the fields read from the link before it.
        let mut link = store.var(Sort::from(sort), 0);
        for _ in 0..LINKS {
            let read: Vec<_> = (fields.iter())
                .map(|&f| store.apply(f, &[link]).unwrap())
                .collect();
            link = store.make(sort, 0, &read).unwrap();
        }
        let model = Valuation::given(&store, &[], &[]).unwrap();
        let mut eval = Eval::new(&store, &model);
        eval.value(link).unwrap();
        // The first link, and each later one with its reads of the one before.
        assert_eq!(eval.evaluations, 1 + LINKS * (FIELDS + 1));
    }

    #[test]
    fn a_term_read_under_each_binding_takes_its_member() {
        let mut store = S::new();
        let ints = store.set_sort(Sort::INT);
        let (one, two) = (store.int(1), store.int(2));
        let [both, only_one, only_two] = [&[one, two][..], &[one], &[two]]
            .map(|members| store.set_op(SetOp::listed(ints), members));
        let x = store.open(Sort::INT);
        let is_one = store.same(x, one).unwrap();
        let is_not_one = store.not(is_one);
        store.close();
        // One body read at two members, and one variable bound twice.
        let each = store.every(both, x, is_one);
        let inner = store.every(only_two, x, is_not_one);
        let outer_body = store.and([is_one, inner]);
        let nested = store.every(only_one, x, outer_body);
        let model = Valuation::given(&store, &[], &[]).unwrap();
        let mut eval = Eval::new(&store, &model);
        assert_eq!(eval.of::<BoolS>(each), Ok(false));
        assert_eq!(eval.of::<BoolS>(nested), Ok(true));
    }

    #[test]
    fn two_values_whose_fields_reach_them_again_are_alike_where_the_other_fields_are() {
        let mut store = S::new();
        let sort = AnySort::new(store.fresh_sort());
        let (next_f, flag_f) = (store.family(), store.family());
        let next = store.function_at(next_f, &[Sort::from(sort)], Sort::from(sort));
        let flag = store.function_at(flag_f, &[Sort::from(sort)], Sort::BOOL);
        store.declare(sort, Data::Record(vec![next, flag])).unwrap();
        let [x, y] = [0, 1].map(|key| store.var(Sort::from(sort), key));
        let same = store.same(x, y).unwrap();
        // Each value's next is itself, so comparing them meets the pair again.
        let atoms = [x, y].map(|t| (t, Value::unknown(Sort::from(sort), t)));
        for (y_flag, alike) in [(true, true), (false, false)] {
            let mut applied = Vec::new();
            for ((t, value), held) in atoms.iter().zip([true, y_flag]) {
                applied.push((store.apply(next, &[*t]).unwrap(), value.clone()));
                applied.push((store.apply(flag, &[*t]).unwrap(), Value::Bool(held)));
            }
            let model = Valuation::given(&store, &atoms, &applied).unwrap();
            let mut eval = Eval::new(&store, &model);
            assert_eq!(eval.of::<BoolS>(same), Ok(alike));
        }
    }
}
