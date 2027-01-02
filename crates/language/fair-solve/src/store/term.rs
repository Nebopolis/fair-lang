//! The store of terms: each built once, by constructors that fold what is
//! already decided, so a term's place is its identity.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use fair_lang_base::{Arena, Rational};

use super::diagram::Names;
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
use crate::answer::{Checked, Defect, Error, NotBuilt};
use crate::difference::Gaps;
use crate::linear::{ArithVar, Compared, Linear, Order, Polarity, Sides};
use crate::profile::{SearchStats, SearchTrace};

/// A part of a sequence: one element written, or a sequence whole.
#[derive(Clone, Copy, PartialEq, Eq)]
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
    super::sort::Sort(form)
}

/// The node of a constant.
fn constant(written: ConstantValue) -> Node {
    Node::Constant(forms::Constant(written))
}

/// The node of the head at the arguments.
fn applied(head: Symbol, args: Box<[TermId]>) -> Node {
    Node::App(forms::App { head, args })
}

/// The head of the sequence operation of the form on sequences of the sort.
fn seq_head(sort: SeqSort, op: SeqOp) -> Symbol {
    Symbol::Seq(SeqHead { sort, op })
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

/// A variable of a statement over a type.
#[derive(Clone, Copy, Debug)]
struct OverType {
    var: TermId,
    /// The number of its binder.
    at: usize,
    /// That it is no value of the type.
    is_none: TermId,
}

/// That `image` is the image of another set, as [`Engine::image_of`] was told:
/// `back` states each of its members to be the value of a member of `from`,
/// one that `takes`, a truth about its variable, holds of where there is one.
///
/// [`Engine::image_of`]: crate::Engine::image_of
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SetImage {
    pub(crate) image: TermId,
    pub(crate) back: TermId,
    pub(crate) from: TermId,
    pub(crate) takes: Option<(TermId, TermId)>,
}

/// The members of a set that a predicate holds of, with what states so.
pub(crate) struct Kept {
    pub(crate) members: TermId,
    /// Each of its members is of the set.
    pub(crate) within: TermId,
    /// A member of the set is one of it exactly where the predicate holds.
    pub(crate) exact: TermId,
}

/// Registered sequence element-count function `func: Seq[T] → Int`
/// counting elements `var` of a sequence satisfying `pred`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SeqCount {
    pub(crate) func: FnSym,
    pub(crate) var: TermId,
    pub(crate) pred: TermId,
}

/// What tells a call that a model gives a wrong value, each way more than the last.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Telling {
    /// Its value, as the caller computes it.
    ByValue,
    /// A statement that fails of it, where one does.
    ByStatement,
    /// What is said of each value of a type, too, of the values that its calls have in
    /// the question before any other.
    AsFits,
}

/// What a search notes of the givens left to tell. A model of the others need not hold
/// what is said of each value of a type where that comes to a call it has no value for.
#[derive(Debug, Default)]
pub(crate) struct FewTold {
    /// The calls they speak of.
    pub(crate) speak_of: HashSet<TermId>,
    /// Those of them whose value in the last model was wrong, which ended the search.
    pub(crate) wrong: Vec<TermId>,
}

/// Every term of one engine, the keys of its variables and families, and
/// what its sorts and functions were declared as.
pub(crate) struct Store<K> {
    terms: Arena<Entry>,
    /// How many terms were asked for, each made or found made before.
    built: u64,
    /// How many terms models were asked the value of since a question last counted them.
    pub(crate) valued: Cell<u64>,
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
    /// Each sort set apart, a family's at its parameters for every sort of the family.
    set_apart: HashSet<AnySort>,
    /// Each parameter of a law that stands for no sort set apart.
    kept_apart: HashSet<AnySort>,
    /// Each family, by its sort at its parameters, whose sorts hold each value of each sort
    /// they are at.
    unions: HashSet<AnySort>,
    /// Each sort that a parameter of a law shares no value with: none where it stands for no
    /// sort.
    told_apart: HashMap<AnySort, HashSet<Option<Sort>>>,
    sorts: usize,
    /// How many binders are open.
    open: usize,
    /// What each application with a held definition is: a truth a
    /// question enters only once a model needs it.
    held: HashMap<TermId, TermId>,
    /// The application that each truth stating what one is, or some of it, is about.
    defines: HashMap<TermId, TermId>,
    /// Ground sort-universe sets registered by `Engine::sort_universe`.
    universes: HashMap<TermId, SortUniverse>,
    /// The one set of the values of a sort that meet a condition, by the set's sort and
    /// what is given and holds of the variable of an outermost binder.
    type_sets: HashMap<(Sort, TermId, TermId), TermId>,
    /// The sets noted as images of others.
    images: HashMap<TermId, SetImage>,
    /// Sequence element-count specifications registered by `Engine::seq_count`.
    seq_counts: HashMap<FnSym, SeqCount>,
    /// Canonical `FnSym` per `(seq_sort, var, pred)` for congruent sequence counts.
    seq_count_fns: HashMap<(SeqSort, TermId, TermId), FnSym>,
    /// Canonical `FnSym` per `(set_sort, var, pred)` for congruent filtered subsets.
    set_filter_fns: HashMap<(SetSort, TermId, TermId), FnSym>,
    /// Filtered-subset specifications `(var, pred)` registered by `Engine::set_filter`.
    set_filters: HashMap<FnSym, (TermId, TermId)>,
    /// What each form of body makes of a collection, by the sorts it takes,
    /// the sort it makes and the variable it reads.
    through_fns: HashMap<(Vec<Sort>, Sort, TermId, Vec<TermId>), FnSym>,
    /// Whether per-search solver telemetry is collected.
    pub(crate) profiling: bool,
    /// What tells a call that a model gives a wrong value.
    pub(crate) telling: Telling,
    /// Whether a joined or cut list is stated to be what its parts are known to be.
    pub(crate) reads_known: bool,
    /// What a search notes of the givens left to tell, where some are and what is
    /// told is told as it fits.
    pub(crate) few: Option<FewTold>,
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
        StoreMark {
            terms: self.terms.next(),
            collections: (
                self.set_sorts.len(),
                self.seq_sorts.len(),
                self.map_sorts.len(),
            ),
            sorts: self.sorts,
            fns: self.fns.len(),
            families: self.families,
        }
    }

    /// The store as it was at `mark`: each term, sort, function and family
    /// made since goes, with what reads one, and its id names nothing until
    /// it is made again.
    pub(crate) fn back_to(&mut self, mark: StoreMark) {
        self.terms.truncate(mark.terms);
        self.index.retain(|_, id| id.index() < mark.terms);
        (self.defines).retain(|id, app| [*id, *app].iter().all(|id| id.index() < mark.terms));
        self.universes.retain(|id, _| id.index() < mark.terms);
        (self.type_sets).retain(|(_, given, holds), set| {
            [*given, *holds, *set]
                .iter()
                .all(|id| id.index() < mark.terms)
        });
        self.images.retain(|id, _| id.index() < mark.terms);
        self.seq_counts.retain(|f, _| f.at < mark.fns);
        self.seq_count_fns.retain(|_, f| f.at < mark.fns);
        self.set_filter_fns.retain(|_, f| f.at < mark.fns);
        self.set_filters.retain(|f, _| f.at < mark.fns);
        self.through_fns.retain(|_, f| f.at < mark.fns);
        self.set_sorts.truncate(mark.collections.0);
        self.seq_sorts.truncate(mark.collections.1);
        self.map_sorts.truncate(mark.collections.2);
        // A fresh sort's id is the count of sorts made when it was made.
        let old = |sort: &AnySort| sort.0 <= mark.sorts;
        self.data.retain(|sort, _| old(sort));
        self.data_forms.retain(|sort, _| old(sort));
        self.data_sorts.retain(|_, sort| old(sort));
        self.set_apart.retain(old);
        self.kept_apart.retain(old);
        self.unions.retain(old);
        self.told_apart.retain(|param, _| old(param));
        self.named_sorts.retain(|_, sort| match sort.0 {
            SortForm::Any(any) => old(&any),
            SortForm::Fin(fin) => fin.id <= mark.sorts,
            SortForm::Bool
            | SortForm::Num(_)
            | SortForm::Set(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_)
            | SortForm::Time => true,
        });
        self.sorts = mark.sorts;
        self.fns.truncate(mark.fns);
        self.families = mark.families;
    }

    pub(crate) fn new() -> Store<K> {
        Store {
            terms: Arena::new(),
            built: 0,
            valued: Cell::new(0),
            index: HashMap::new(),
            keys: HashMap::new(),
            placed: Vec::new(),
            fns: Vec::new(),
            families: 0,
            named_sorts: HashMap::new(),
            set_sorts: Vec::new(),
            seq_sorts: Vec::new(),
            map_sorts: Vec::new(),
            data: HashMap::new(),
            data_forms: HashMap::new(),
            data_sorts: HashMap::new(),
            set_apart: HashSet::new(),
            kept_apart: HashSet::new(),
            unions: HashSet::new(),
            told_apart: HashMap::new(),
            sorts: 0,
            open: 0,
            held: HashMap::new(),
            defines: HashMap::new(),
            universes: HashMap::new(),
            type_sets: HashMap::new(),
            images: HashMap::new(),
            seq_counts: HashMap::new(),
            seq_count_fns: HashMap::new(),
            set_filter_fns: HashMap::new(),
            set_filters: HashMap::new(),
            through_fns: HashMap::new(),
            profiling: false,
            telling: Telling::ByValue,
            reads_known: false,
            few: None,
            searches: Vec::new(),
            halted: None,
            #[cfg(test)]
            entered: 0,
        }
    }

    /// Registers `univ` as the ground sort-universe specification for `univ.set`.
    pub(crate) fn register_universe(&mut self, univ: SortUniverse) {
        self.universes.insert(univ.set, univ);
    }

    /// The set of every value `univ` describes: the one registered first of all that ask
    /// the same of their values, so that what is said of each value of a type is one term
    /// wherever it is said.
    pub(crate) fn one_universe(&mut self, univ: SortUniverse) -> Checked<SortUniverse> {
        let var = self.local(self.sort(univ.var), 1);
        let given = self.subst(univ.given, univ.var, var)?;
        let holds = self.subst(univ.holds, univ.var, var)?;
        let asked = (self.sort(univ.set), given, holds);
        let set = *self.type_sets.entry(asked).or_insert(univ.set);
        let univ = SortUniverse {
            set,
            var,
            given,
            holds,
        };
        self.register_universe(univ);
        Ok(univ)
    }

    /// The registered sort-universe specification for `set`, if any.
    pub(crate) fn universe_of(&self, set: TermId) -> Option<SortUniverse> {
        self.universes.get(&set).copied()
    }

    /// Notes a set as the image of another.
    pub(crate) fn note_image(&mut self, image: SetImage) {
        self.images.insert(image.image, image);
    }

    /// The set as the image of another, where it was noted as one.
    pub(crate) fn image(&self, set: TermId) -> Option<SetImage> {
        self.images.get(&set).copied()
    }

    /// Canonical sequence element-count function for `(seq_sort, var, pred)`,
    /// registering a fresh `FnSym` on first use so equal sequences share one symbol.
    pub(crate) fn seq_count_fn(&mut self, seq_sort: SeqSort, var: TermId, pred: TermId) -> FnSym {
        let key = (seq_sort, var, pred);
        if let Some(&func) = self.seq_count_fns.get(&key) {
            return func;
        }
        let family = self.family();
        let func = self.function_at(family, &[seq_sort.sort()], Sort::INT);
        self.seq_counts.insert(func, SeqCount { func, var, pred });
        self.seq_count_fns.insert(key, func);
        func
    }

    /// The registered sequence element-count specification for `func`, if any.
    pub(crate) fn seq_count_of(&self, func: FnSym) -> Option<SeqCount> {
        self.seq_counts.get(&func).copied()
    }

    /// Applies a registered sequence element-count function `func` to `seq`.
    pub(crate) fn seq_count_apply(&mut self, func: FnSym, seq: TermId) -> TermId {
        self.intern(applied(Symbol::Fn(func), Box::new([seq])))
    }

    /// Canonical filtered-subset function `Set[T] → Set[T]` for `(set_sort, var, pred)`.
    pub(crate) fn set_filter_fn(&mut self, set_sort: SetSort, var: TermId, pred: TermId) -> FnSym {
        let key = (set_sort, var, pred);
        if let Some(&func) = self.set_filter_fns.get(&key) {
            return func;
        }
        let family = self.family();
        let sort = set_sort.sort();
        let func = self.function_at(family, &[sort], sort);
        self.set_filter_fns.insert(key, func);
        self.set_filters.insert(func, (var, pred));
        func
    }

    /// What `body`, which reads `var`, makes of `from`, of the sort `made`: a
    /// function of `from` and of each value the body reads from outside, one
    /// for each form of body.
    pub(crate) fn made_through(
        &mut self,
        from: TermId,
        made: Sort,
        (var, body): (TermId, &[TermId]),
    ) -> Checked<TermId> {
        let mut outside = Outside::default();
        let form: Checked<Vec<TermId>> = (body.iter())
            .map(|part| self.rewrite(*part, &mut outside))
            .collect();
        let args: Vec<TermId> = std::iter::once(from).chain(outside.values).collect();
        let takes: Vec<Sort> = args.iter().map(|arg| self.sort(*arg)).collect();
        let key = (takes, made, var, form?);
        let func = if let Some(&func) = self.through_fns.get(&key) {
            func
        } else {
            let family = self.family();
            let func = self.function_at(family, &key.0, made);
            self.through_fns.insert(key, func);
            func
        };
        Ok(self.intern(applied(Symbol::Fn(func), args.into())))
    }

    /// Predicate `(bound_var, pred)` captured by a canonical `SeqCount` or `set_filter`
    /// function symbol on `node`, if any.
    pub(crate) fn hidden_pred(&self, node: &Node) -> Option<(TermId, TermId)> {
        let Node::App(forms::App {
            head: Symbol::Fn(f),
            ..
        }) = node
        else {
            return None;
        };
        if let Some(spec) = self.seq_counts.get(f) {
            return Some((spec.var, spec.pred));
        }
        self.set_filters.get(f).copied()
    }

    /// Applies a canonical filtered-subset function `func` to `set`.
    pub(crate) fn set_filter_apply(&mut self, func: FnSym, set: TermId) -> TermId {
        self.intern(applied(Symbol::Fn(func), Box::new([set])))
    }

    /// The members of `set` that `pred`, a truth about `var`, holds of.
    pub(crate) fn kept(
        &mut self,
        (sort, set): (SetSort, TermId),
        (var, pred): (TermId, TermId),
    ) -> Kept {
        let func = self.set_filter_fn(sort, var, pred);
        let members = self.set_filter_apply(func, set);
        let in_set = self.in_set(var, set);
        let within = self.every(members, var, in_set);
        let is_kept = self.in_set(var, members);
        let same = self.iff(is_kept, pred);
        let exact = self.every(set, var, same);
        Kept {
            members,
            within,
            exact,
        }
    }

    /// How many terms were asked for so far, each made or found made
    /// before: the work the store has done.
    pub(crate) fn built(&self) -> u64 {
        self.built
    }

    /// Total number of interned terms in the store.
    pub(crate) fn term_count(&self) -> usize {
        self.terms.next()
    }

    pub(crate) fn get(&self, id: TermId) -> &Entry {
        self.terms.get(id)
    }

    pub(crate) fn sort(&self, id: TermId) -> Sort {
        self.get(id).sort
    }

    /// The application the term is, where it is one.
    pub(crate) fn app(&self, id: TermId) -> Option<&forms::App> {
        if let Node::App(app) = &self.get(id).node {
            Some(app)
        } else {
            None
        }
    }

    /// The function the handle names.
    pub(crate) fn function(&self, f: FnSym) -> &Function {
        &self.fns[f.at]
    }

    /// The member sort of the set sort.
    pub(crate) fn member_of(&self, set: SetSort) -> Sort {
        self.set_sorts[set.0]
    }

    /// The element sort of the sequence sort.
    pub(crate) fn element_of(&self, seq: SeqSort) -> Sort {
        self.seq_sorts[seq.0]
    }

    /// The key and value sorts of the map sort.
    pub(crate) fn entries_of(&self, map: MapSort) -> (Sort, Sort) {
        self.map_sorts[map.0]
    }

    /// The count of the set sorts made, each made after its member sort.
    pub(crate) fn set_sorts(&self) -> usize {
        self.set_sorts.len()
    }

    /// The member sort of a set term's sort, where it is a set.
    pub(crate) fn member_sort(&self, set: TermId) -> Option<(SetSort, Sort)> {
        let SortForm::Set(s) = self.sort(set).0 else {
            return None;
        };
        Some((s, self.member_of(s)))
    }

    /// The sort of a sequence term, and the sort of its elements, where it
    /// is a sequence.
    pub(crate) fn element_sort(&self, seq: TermId) -> Option<(SeqSort, Sort)> {
        let SortForm::Seq(s) = self.sort(seq).0 else {
            return None;
        };
        Some((s, self.element_of(s)))
    }

    /// The sort of a map term, and its key and value sorts, where it is a
    /// map.
    pub(crate) fn entry_sorts(&self, map: TermId) -> Option<(MapSort, Sort, Sort)> {
        let SortForm::Map(m) = self.sort(map).0 else {
            return None;
        };
        let (key, value) = self.entries_of(m);
        Some((m, key, value))
    }

    /// What the data sort's values are made of, where it is one.
    pub(crate) fn data(&self, sort: Sort) -> Option<&Data> {
        let SortForm::Any(any) = sort.0 else {
            return None;
        };
        self.data.get(&any)
    }

    /// Whether `f` reads a field or the variant of the values of a data
    /// sort.
    pub(crate) fn reads_data(&self, f: FnSym) -> bool {
        let &[taken] = &*self.function(f).takes else {
            return false;
        };
        self.data(taken).is_some_and(|data| {
            data.tag() == Some(f) || (data.variants().iter()).any(|fields| fields.contains(&f))
        })
    }

    /// A new sort's number, unlike every other's.
    pub(crate) fn fresh_sort(&mut self) -> usize {
        self.sorts += 1;
        self.sorts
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
        if let Some(&sort) = self.named_sorts.get(&key) {
            return form(sort).ok_or(Error::KEY_TAKEN);
        }
        let sort = made(self);
        self.named_sorts.insert(key, sort.into());
        Ok(sort)
    }

    /// Makes the opaque sort a data sort whose values `data` gives: each
    /// function it names reads a value of the sort, and a finite tag's sort
    /// has one value for each variant. A sort declared twice is declared
    /// alike.
    pub(crate) fn declare(&mut self, sort: AnySort, data: Data) -> Result<(), Error> {
        if let Some(had) = self.data.get(&sort) {
            return if *had == data {
                Ok(())
            } else {
                Err(Error::REDECLARED)
            };
        }
        let reads = |f: FnSym| *self.function(f).takes == [Sort::from(sort)];
        let fields = data.variants().iter().flatten();
        if !(fields.copied().chain(data.tag())).all(reads) {
            return Err(Error::MISDECLARED);
        }
        if let Data::Tagged { tag, variants } = &data
            && usize::try_from(tag.result().size.get()) != Ok(variants.len())
        {
            return Err(Error::MISDECLARED);
        }
        self.declared(sort, data);
        Ok(())
    }

    /// Holds `data` as what the sort's values are made of, and declares
    /// each sort of its family at other sorts alike.
    fn declared(&mut self, sort: AnySort, data: Data) {
        self.data.insert(sort, data);
        let mut instances: Vec<AnySort> = (self.data_forms.iter())
            .filter(|(one, (family, _))| *family == sort && **one != sort)
            .map(|(one, _)| *one)
            .collect();
        instances.sort_unstable_by_key(|one| one.0);
        for one in instances {
            self.declare_instance(one);
        }
    }

    /// The data family with the key, over the opaque sorts `params`: its
    /// sort at its parameters, which [`Store::declare`] declares. A key
    /// made into a sort of another form or over other parameters is
    /// refused.
    pub(crate) fn data_family(&mut self, key: K, params: &[AnySort]) -> Result<AnySort, Error> {
        let family = self.sort_named(
            key,
            |sort| match sort.0 {
                SortForm::Any(any) => Some(any),
                SortForm::Bool
                | SortForm::Num(_)
                | SortForm::Fin(_)
                | SortForm::Set(_)
                | SortForm::Char
                | SortForm::Seq(_)
                | SortForm::Map(_)
                | SortForm::Time => None,
            },
            |store| AnySort::new(store.fresh_sort()),
        )?;
        let parts: Box<[Sort]> = params.iter().map(|p| Sort::from(*p)).collect();
        match self.data_forms.get(&family) {
            Some((own, had)) if *own == family && *had == parts => return Ok(family),
            Some(_) => return Err(Error::KEY_TAKEN),
            None => {}
        }
        self.data_forms.insert(family, (family, parts.clone()));
        self.data_sorts.insert((family, parts), family);
        Ok(family)
    }

    /// The sort of the family whose sort at its parameters is `family`,
    /// at `parts` put for them, declared as the family is at those sorts.
    pub(crate) fn data_at(&mut self, family: AnySort, parts: &[Sort]) -> Result<AnySort, Error> {
        let Some((own, params)) = self.data_forms.get(&family) else {
            return Err(Error::NOT_FAMILY);
        };
        if *own != family {
            return Err(Error::NOT_FAMILY);
        }
        if params.len() != parts.len() {
            return Err(Error::WRONG_COUNT);
        }
        Ok(self.family_at(family, parts.into()))
    }

    /// The sort of the family `family` at `parts`, one for each of its
    /// parameters.
    fn family_at(&mut self, family: AnySort, parts: Box<[Sort]>) -> AnySort {
        let key = (family, parts);
        if let Some(found) = self.data_sorts.get(&key) {
            return *found;
        }
        let sort = AnySort::new(self.fresh_sort());
        self.data_forms.insert(sort, key.clone());
        self.data_sorts.insert(key, sort);
        if self.data.contains_key(&family) {
            self.declare_instance(sort);
        }
        sort
    }

    /// Declares the sort of a family at some sorts as the family's
    /// declaration reads at them: each function at those sorts reads a
    /// value of the sort, so it needs no check.
    fn declare_instance(&mut self, sort: AnySort) {
        let Some((family, parts)) = self.data_forms.get(&sort).cloned() else {
            return;
        };
        let (Some((_, params)), Some(data)) = (
            self.data_forms.get(&family).cloned(),
            self.data.get(&family).cloned(),
        ) else {
            return;
        };
        let params: Vec<AnySort> = params
            .iter()
            .filter_map(|p| match p.0 {
                SortForm::Any(any) => Some(any),
                SortForm::Bool
                | SortForm::Num(_)
                | SortForm::Fin(_)
                | SortForm::Set(_)
                | SortForm::Char
                | SortForm::Seq(_)
                | SortForm::Map(_)
                | SortForm::Time => None,
            })
            .collect();
        let data = data.map(|f| self.resorted_fn(f, &params, &parts));
        self.declared(sort, data);
    }

    /// The family and the sorts put for its parameters of a data sort of
    /// a family.
    fn data_form(&self, sort: AnySort) -> Option<&(AnySort, Box<[Sort]>)> {
        self.data_forms.get(&sort)
    }

    /// The terms a term is built from.
    pub(crate) fn parts(node: &Node) -> Vec<TermId> {
        match &node {
            Node::Constant(_) | Node::Local(_) => Vec::new(),
            Node::Own(forms::Own(own)) => match own {
                Owned::Var(..) => Vec::new(),
                Owned::Witness(_, x, _) => vec![*x],
            },
            Node::Not(forms::Not(x)) => vec![*x],
            Node::And(forms::And(ps)) | Node::Or(forms::Or(ps)) => ps.to_vec(),
            Node::App(app) => app.args.to_vec(),
            Node::Ite(forms::Ite(parts)) => parts.to_vec(),
            Node::Sum(forms::Sum(l)) => l.terms().map(|(v, _)| v.id).collect(),
            Node::AtMost(forms::AtMost(sides)) => sides.holds.vars().map(|v| v.id).collect(),
            Node::Product(forms::Product(a, b)) | Node::Same(forms::Same(a, b)) => {
                vec![*a, *b]
            }
            Node::Within(gaps) => gaps.said(true).points().to_vec(),
            Node::Every(every) => vec![every.set, every.body],
            Node::Forall(law) => vec![law.body],
        }
    }

    fn sort_of(&self, node: &Node) -> Sort {
        let numbers = |num: NumSort| of_form(SortForm::Num(num));
        match &node {
            Node::Own(forms::Own(own)) => own.sort(),
            Node::Local(forms::Local(sort, _)) => *sort,
            Node::Constant(forms::Constant(written)) => match written {
                ConstantValue::Truth(_) => Sort::BOOL,
                ConstantValue::Value(v) => Sort::from(v.sort),
                ConstantValue::Char(_) => Sort::CHAR,
            },
            Node::Sum(forms::Sum(l)) => numbers(l.numbers()),
            Node::Product(forms::Product(a, b)) => {
                numbers(self.linear(*a).numbers().meet(self.linear(*b).numbers()))
            }
            Node::Ite(forms::Ite([_, then, other])) => self.sort(*then).meet(self.sort(*other)),
            Node::App(forms::App { head, args }) => self.applied_sort(*head, args),
            Node::Not(_)
            | Node::And(_)
            | Node::Or(_)
            | Node::AtMost(_)
            | Node::Within(_)
            | Node::Same(_)
            | Node::Every(_)
            | Node::Forall(_) => Sort::BOOL,
        }
    }

    /// The sort of the head at the arguments.
    fn applied_sort(&self, head: Symbol, args: &[TermId]) -> Sort {
        match head {
            Symbol::Size => Sort::INT,
            Symbol::Member => Sort::BOOL,
            Symbol::Fn(f) => self.function(f).result,
            Symbol::Set(op) => match op {
                SetOp::Combined(_) => self.sort(args[0]),
                SetOp::Listed(listed) => of_form(SortForm::Set(listed.0)),
                SetOp::Range(range) => of_form(SortForm::Set(range.0)),
            },
            Symbol::Seq(SeqHead { sort, op }) => match op {
                SeqOp::Moves(Moving::Singly(outer)) => of_form(SortForm::Seq(outer)),
                SeqOp::Listed | SeqOp::Moves(_) | SeqOp::TrimEnd => of_form(SortForm::Seq(sort)),
                SeqOp::Length | SeqOp::Index | SeqOp::LastIndex => Sort::INT,
                SeqOp::At => self.element_of(sort),
                SeqOp::Members(set) => of_form(SortForm::Set(set)),
                SeqOp::Contains => Sort::BOOL,
                SeqOp::Flatten(inner) => of_form(SortForm::Seq(inner)),
            },
            Symbol::Map(MapHead { sort, op }) => match op {
                MapOp::Empty => of_form(SortForm::Map(sort)),
                MapOp::Keys(set) => of_form(SortForm::Set(set)),
                MapOp::Get => self.entries_of(sort).1,
            },
            Symbol::Make(MakeHead { sort, .. }) => Sort::from(sort),
            Symbol::Decimal(DecimalHead { text, op }) => match op {
                DecimalOp::Text => of_form(SortForm::Seq(text)),
                DecimalOp::Digit(_) | DecimalOp::Read => Sort::INT,
            },
        }
    }

    fn intern(&mut self, node: Node) -> TermId {
        self.built = self.built.saturating_add(1);
        if let Some(&id) = self.index.get(&node) {
            return id;
        }
        let mut free: Vec<usize> = (Self::parts(&node).iter())
            .flat_map(|&p| self.get(p).free.iter().copied())
            .collect();
        let binds: &[TermId] = match &node {
            Node::Local(forms::Local(_, own)) => {
                free.push(*own);
                &[]
            }
            Node::Every(every) => std::slice::from_ref(&every.var),
            Node::Forall(law) => &law.vars,
            Node::Constant(_)
            | Node::Own(_)
            | Node::Not(_)
            | Node::And(_)
            | Node::Or(_)
            | Node::Sum(_)
            | Node::Product(_)
            | Node::AtMost(_)
            | Node::Within(_)
            | Node::Same(_)
            | Node::App(_)
            | Node::Ite(_) => &[],
        };
        let bound: Vec<usize> = binds.iter().filter_map(|v| self.local_of(*v)).collect();
        free.retain(|f| !bound.contains(f));
        free.sort_unstable();
        free.dedup();
        let sort = self.sort_of(&node);
        let id = self.terms.alloc(Entry {
            node: node.clone(),
            sort,
            free: free.into(),
        });
        self.index.insert(node, id);
        id
    }

    /// The number of the bound variable a term is.
    fn local_of(&self, var: TermId) -> Option<usize> {
        if let Node::Local(forms::Local(_, own)) = self.get(var).node {
            Some(own)
        } else {
            None
        }
    }

    /// The truth the term is, where it is one written.
    pub(crate) fn truth_of(&self, t: TermId) -> Option<bool> {
        if let Node::Constant(forms::Constant(ConstantValue::Truth(b))) = self.get(t).node {
            Some(b)
        } else {
            None
        }
    }

    /// Whether `t` is a top-level structural constructor (data `Make`, listed set, or listed sequence).
    pub(crate) fn is_constructed(&self, t: TermId) -> bool {
        let Some(app) = self.app(t) else {
            return false;
        };
        matches!(
            app.head,
            Symbol::Make(_)
                | Symbol::Set(SetOp::Listed(_))
                | Symbol::Seq(SeqHead {
                    op: SeqOp::Listed,
                    ..
                })
        )
    }

    /// Whether `t` is a small pure structural DAG with no quantifiers, conditionals,
    /// or uninterpreted function calls.
    pub(crate) fn is_pure_structural(&self, root: TermId) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![root];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            if seen.len() > 64 {
                return false;
            }
            let node = &self.get(t).node;
            match node {
                Node::Constant(_)
                | Node::Own(_)
                | Node::Local(_)
                | Node::Not(_)
                | Node::And(_)
                | Node::Or(_)
                | Node::Same(_) => {}
                Node::App(app) => match app.head {
                    Symbol::Make(_)
                    | Symbol::Set(SetOp::Listed(_) | SetOp::Combined(_))
                    | Symbol::Seq(SeqHead {
                        op: SeqOp::Listed, ..
                    })
                    | Symbol::Map(MapHead {
                        op: MapOp::Empty, ..
                    }) => {}
                    _ => return false,
                },
                Node::Every(_)
                | Node::Forall(_)
                | Node::Ite(_)
                | Node::Sum(_)
                | Node::Product(_)
                | Node::AtMost(_)
                | Node::Within(_) => return false,
            }
            stack.extend(Self::parts(node));
        }
        true
    }

    /// Whether `root` contains any `Every` or `Forall` subterm.
    pub(crate) fn has_quantifier(&self, root: TermId) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![root];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = &self.get(t).node;
            if matches!(node, Node::Every(_) | Node::Forall(_)) {
                return true;
            }
            stack.extend(Self::parts(node));
            if let Some((_, pred)) = self.hidden_pred(node) {
                stack.push(pred);
            }
        }
        false
    }

    /// Whether `root` contains any `Every` subterm ranging over a registered `SortUniverse`.
    pub(crate) fn contains_universe(&self, root: TermId) -> bool {
        if self.universes.is_empty() {
            return false;
        }
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![root];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = &self.get(t).node;
            if let Node::Every(every) = node
                && self.universes.contains_key(&every.set)
            {
                return true;
            }
            stack.extend(Self::parts(node));
            if let Some((_, pred)) = self.hidden_pred(node) {
                stack.push(pred);
            }
        }
        false
    }

    pub(crate) fn konst(&mut self, b: bool) -> TermId {
        self.intern(constant(ConstantValue::Truth(b)))
    }

    /// The term of the truth, where one was built.
    pub(crate) fn truth_term(&self, b: bool) -> Option<TermId> {
        self.index.get(&constant(ConstantValue::Truth(b))).copied()
    }

    pub(crate) fn var(&mut self, sort: Sort, key: K) -> TermId {
        let at = if let Some(at) = self.keys.get(&key) {
            *at
        } else {
            let next = self.placed.len();
            self.keys.insert(key.clone(), next);
            self.placed.push(key);
            next
        };
        self.intern(Node::Own(forms::Own(Owned::Var(sort, at))))
    }

    /// The variables the terms are built of whose key `input` holds of, and
    /// each application they are built of that reads such variables alone
    /// and no bound one, each once.
    pub(crate) fn inputs(&self, roots: &[TermId], input: &dyn Fn(&K) -> bool) -> Vec<TermId> {
        self.of_inputs(roots, input).1
    }

    /// Whether each term the terms are built of reads variables whose key
    /// `input` holds of alone, and no bound one, with what [`Self::inputs`] gives.
    pub(crate) fn of_inputs(
        &self,
        roots: &[TermId],
        input: &dyn Fn(&K) -> bool,
    ) -> (HashMap<TermId, bool>, Vec<TermId>) {
        let mut only: HashMap<TermId, bool> = HashMap::new();
        let mut found = Vec::new();
        let mut todo: Vec<(TermId, bool)> = roots.iter().map(|t| (*t, false)).collect();
        while let Some((t, parts_done)) = todo.pop() {
            if only.contains_key(&t) {
                continue;
            }
            let entry = self.get(t);
            let parts = Self::parts(&entry.node);
            let hidden = self.hidden_pred(&entry.node);
            if !parts_done && (!parts.is_empty() || hidden.is_some()) {
                todo.push((t, true));
                todo.extend(parts.iter().map(|p| (*p, false)));
                if let Some((_, pred)) = hidden {
                    todo.push((pred, false));
                }
                continue;
            }
            let built_of =
                || entry.free.is_empty() && parts.iter().all(|p| only.get(p) == Some(&true));
            let (reads_inputs, found_one) = match &entry.node {
                Node::Own(forms::Own(Owned::Var(_, at))) => {
                    let reads = self.placed.get(*at).is_some_and(input);
                    (reads, reads)
                }
                Node::Own(forms::Own(Owned::Witness(..))) | Node::Local(_) => (false, false),
                Node::Constant(_) => (true, false),
                Node::App(_) => {
                    let reads = built_of()
                        && hidden.is_none_or(|(var, pred)| self.pred_only_inputs(pred, var, input));
                    (reads, reads)
                }
                Node::Not(_)
                | Node::And(_)
                | Node::Or(_)
                | Node::Sum(_)
                | Node::Product(_)
                | Node::AtMost(_)
                | Node::Within(_)
                | Node::Same(_)
                | Node::Ite(_)
                | Node::Every(_)
                | Node::Forall(_) => (built_of(), false),
            };
            only.insert(t, reads_inputs);
            if found_one {
                found.push(t);
            }
        }
        (only, found)
    }

    /// Whether a predicate captured by `SeqCount` or `set_filter` reads only its
    /// own bound variable `var` (plus inner binder variables) and variables for
    /// which `input` holds.
    fn pred_only_inputs(&self, pred: TermId, var: TermId, input: &dyn Fn(&K) -> bool) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut bound = vec![var];
        let mut stack = vec![pred];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = &self.get(t).node;
            match node {
                Node::Own(forms::Own(Owned::Var(_, at))) => {
                    if !self.placed.get(*at).is_some_and(input) {
                        return false;
                    }
                }
                Node::Own(forms::Own(Owned::Witness(..))) => return false,
                Node::Local(_) => {
                    if !bound.contains(&t) {
                        return false;
                    }
                }
                Node::Every(every) => {
                    bound.push(every.var);
                    stack.push(every.set);
                    stack.push(every.body);
                }
                Node::Forall(law) => {
                    bound.extend(law.vars.iter().copied());
                    stack.push(law.body);
                }
                _ => {
                    stack.extend(Self::parts(node));
                    if let Some((inner_var, inner_pred)) = self.hidden_pred(node) {
                        bound.push(inner_var);
                        stack.push(inner_pred);
                    }
                }
            }
        }
        true
    }

    /// The keys of the variables the terms read, each once.
    pub(crate) fn reads(&self, terms: &[TermId]) -> Vec<&K> {
        self.vars_read(terms).map(|(_, key)| key).collect()
    }

    /// The variables the terms read whose key `picks` holds of, each once.
    pub(crate) fn vars(&self, terms: &[TermId], picks: &dyn Fn(&K) -> bool) -> Vec<TermId> {
        (self.vars_read(terms))
            .filter(|(_, key)| picks(key))
            .map(|(var, _)| var)
            .collect()
    }

    /// Whether a count or a filter in `root` reads one of the variables `vars` by what
    /// it asks of each member.
    pub(crate) fn counts_by(&self, root: TermId, vars: &[TermId]) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![root];
        while let Some(t) = todo.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = &self.get(t).node;
            if let Some((_, pred)) = self.hidden_pred(node) {
                let read = self.vars(&[pred], &|_| true);
                if read.iter().any(|var| vars.contains(var)) {
                    return true;
                }
                todo.push(pred);
            }
            todo.extend(Self::parts(node));
        }
        false
    }

    /// The variables the terms read, each once, with its key.
    fn vars_read(&self, terms: &[TermId]) -> impl Iterator<Item = (TermId, &K)> {
        let mut seen = std::collections::HashSet::new();
        let mut vars = Vec::new();
        let mut todo = terms.to_vec();
        while let Some(t) = todo.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = &self.get(t).node;
            if let Node::Own(forms::Own(Owned::Var(_, at))) = node {
                vars.extend(self.placed.get(*at).map(|key| (t, key)));
            }
            todo.extend(Self::parts(node));
            if let Some((_, pred)) = self.hidden_pred(node) {
                todo.push(pred);
            }
        }
        vars.into_iter()
    }

    /// Opens a binder: the variable it binds, numbered by how many binders
    /// are open around it, so two bodies built alike are one term.
    pub(crate) fn open(&mut self, sort: Sort) -> TermId {
        self.open += 1;
        self.intern(Node::Local(forms::Local(sort, self.open)))
    }

    /// The variable of a binder numbered `nth`.
    pub(crate) fn local(&mut self, sort: Sort, nth: usize) -> TermId {
        self.intern(Node::Local(forms::Local(sort, nth)))
    }

    /// Whether any binder is currently open.
    pub(crate) const fn is_open(&self) -> bool {
        self.open > 0
    }

    /// Whether a binder is open or a term of `ids` reads a bound variable no
    /// binder binds.
    pub(crate) fn reads_bound(&self, ids: impl IntoIterator<Item = TermId>) -> bool {
        self.open > 0 || ids.into_iter().any(|id| !self.get(id).free.is_empty())
    }

    /// Closes the binder opened last.
    pub(crate) fn close(&mut self) {
        self.open = self.open.saturating_sub(1);
    }

    pub(crate) fn value(&mut self, value: FinValue) -> TermId {
        self.intern(constant(ConstantValue::Value(value)))
    }

    pub(crate) fn not(&mut self, t: TermId) -> TermId {
        if let Some(b) = self.truth_of(t) {
            self.konst(!b)
        } else if let Node::Not(forms::Not(x)) = self.get(t).node {
            x
        } else {
            self.intern(Node::Not(forms::Not(t)))
        }
    }

    /// The parts joined: nested joins of the same kind flattened, decided
    /// parts folded, each part once.
    fn junction(&mut self, parts: impl IntoIterator<Item = TermId>, join: Join) -> TermId {
        // The constant that leaves a join of this kind as its other parts.
        let unit = join == Join::All;
        let mut out: Vec<TermId> = Vec::new();
        for p in parts {
            match (&self.get(p).node, join) {
                (Node::Constant(forms::Constant(ConstantValue::Truth(b))), _) if *b == unit => {}
                (Node::Constant(forms::Constant(ConstantValue::Truth(_))), _) => {
                    return self.konst(!unit);
                }
                (Node::And(forms::And(inner)), Join::All)
                | (Node::Or(forms::Or(inner)), Join::Any) => {
                    out.extend(inner.iter());
                }
                _ => out.push(p),
            }
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|p| seen.insert(*p));
        match (out.as_slice(), join) {
            ([], _) => self.konst(unit),
            ([one], _) => *one,
            (_, Join::All) => self.intern(Node::And(forms::And(out.into()))),
            (_, Join::Any) => self.intern(Node::Or(forms::Or(out.into()))),
        }
    }

    pub(crate) fn and(&mut self, parts: impl IntoIterator<Item = TermId>) -> TermId {
        self.junction(parts, Join::All)
    }

    pub(crate) fn or(&mut self, parts: impl IntoIterator<Item = TermId>) -> TermId {
        self.junction(parts, Join::Any)
    }

    /// The terms a bool term holds through: an `and`'s parts, else the term
    /// itself.
    pub(crate) fn conjuncts(&self, t: TermId) -> Vec<TermId> {
        if let Node::And(and) = &self.get(t).node {
            and.parts().to_vec()
        } else {
            vec![t]
        }
    }

    /// `t`, or where it says a few things of each member of a set, each of those.
    pub(crate) fn each_of(&mut self, t: TermId) -> Vec<TermId> {
        let Node::Every(forms::Every { set, var, body }) = self.get(t).node else {
            return vec![t];
        };
        let parts = self.conjuncts(body).into_iter();
        parts.map(|part| self.every(set, var, part)).collect()
    }

    pub(crate) fn implies(&mut self, a: TermId, b: TermId) -> TermId {
        let not_a = self.not(a);
        let implied = self.or([not_a, b]);
        if let Some(&app) = self.defines.get(&b) {
            self.defines.insert(implied, app);
        }
        implied
    }

    /// Notes that each part of `holds` states what the application `app` is.
    pub(crate) fn note_definition(&mut self, app: TermId, holds: TermId) {
        let parts = self.conjuncts(holds);
        self.defines
            .extend(parts.into_iter().map(|part| (part, app)));
    }

    pub(crate) fn iff(&mut self, a: TermId, b: TermId) -> TermId {
        let (there, back) = (self.implies(a, b), self.implies(b, a));
        self.and([there, back])
    }

    /// The value of `then` where `cond` holds, else of `other`, two terms
    /// whose sorts meet. Of truths it is the connective.
    pub(crate) fn ite(&mut self, cond: TermId, then: TermId, other: TermId) -> TermId {
        match self.truth_of(cond) {
            Some(true) => return then,
            Some(false) => return other,
            None if then == other => return then,
            None => {}
        }
        if self.sort(then) == Sort::BOOL {
            let (one, not) = (self.and([cond, then]), self.not(cond));
            let two = self.and([not, other]);
            return self.or([one, two]);
        }
        self.intern(Node::Ite(forms::Ite([cond, then, other])))
    }

    /// `t` with each read of a value that is made, or of a choice of one, as what it is
    /// made of. A term to look at: no fact of the read stands on it.
    pub(crate) fn read_made(&mut self, t: TermId) -> Checked<TermId> {
        let done = HashMap::new();
        self.rewrite(t, &mut ReadMade { done })
    }

    /// What `read`, which reads a field or the variant of a data sort, gives of `of`.
    fn read_of(&mut self, read: FnSym, of: TermId) -> Option<TermId> {
        let made = self.app(of).and_then(|app| match app.head {
            Symbol::Make(head) => Some((head.place, app.args.to_vec())),
            _ => None,
        });
        if let Some((place, args)) = made {
            let data = self.data(self.sort(of))?.clone();
            if data.tag() == Some(read) {
                return self.variant_tag(&data, place);
            }
            let at = data
                .variants()
                .get(place)?
                .iter()
                .position(|own| *own == read);
            if let Some(at) = at {
                return args.get(at).copied();
            }
        } else if let Node::Ite(forms::Ite([cond, then, other])) = self.get(of).node {
            let (then, other) = (self.read_of(read, then)?, self.read_of(read, other)?);
            return Some(self.ite(cond, then, other));
        }
        self.apply(read, &[of]).ok()
    }

    /// The choice of [`Self::ite`], where a choice in it by the same truth is made.
    pub(crate) fn choice(&mut self, cond: TermId, then: TermId, other: TermId) -> TermId {
        let not = self.not(cond);
        let made = |store: &Store<K>, of: TermId, holds: bool| match &store.get(of).node {
            Node::Ite(forms::Ite([by, a, b])) if *by == cond => Some(if holds { *a } else { *b }),
            Node::Ite(forms::Ite([by, a, b])) if *by == not => Some(if holds { *b } else { *a }),
            _ => None,
        };
        match (made(self, then, true), made(self, other, false)) {
            (None, None) => self.ite(cond, then, other),
            (then_in, other_in) => {
                self.choice(cond, then_in.unwrap_or(then), other_in.unwrap_or(other))
            }
        }
    }

    /// A numeric term as a sum.
    pub(crate) fn linear(&self, t: TermId) -> Linear {
        if let Node::Sum(forms::Sum(sum)) = &self.get(t).node {
            return sum.clone();
        }
        Linear::var(ArithVar::of(t, self.sort(t)))
    }

    /// The term of a sum: the variable itself where the sum is one.
    pub(crate) fn num(&mut self, sum: Linear) -> TermId {
        match sum.as_var() {
            Some(v) => v.id,
            None => self.intern(Node::Sum(forms::Sum(sum))),
        }
    }

    /// The term of a sum, with the sort of numbers it is of.
    pub(crate) fn number(&mut self, sum: Linear) -> Numbered {
        Numbered {
            sort: sum.numbers(),
            id: self.num(sum),
        }
    }

    pub(crate) fn product(&mut self, a: TermId, b: TermId) -> Checked<Numbered> {
        let (left, right) = (self.linear(a), self.linear(b));
        Ok(match (left.constant_value(), right.constant_value()) {
            (Some(k), _) => self.number(right.times(k)?),
            (_, Some(k)) => self.number(left.times(k)?),
            (None, None) => Numbered {
                sort: left.numbers().meet(right.numbers()),
                id: self.intern(Node::Product(forms::Product(a.min(b), a.max(b)))),
            },
        })
    }

    /// `sum ≤ 0` or `sum < 0`.
    pub(crate) fn bound(&mut self, sum: &Linear, order: Order) -> Checked<TermId> {
        Ok(match Sides::of(sum, order)? {
            Compared::Truth(truth) => self.konst(truth),
            Compared::Reads((sides, polarity)) => {
                let leaf = self.intern(Node::AtMost(forms::AtMost(Box::new(sides))));
                if polarity.negated() {
                    self.not(leaf)
                } else {
                    leaf
                }
            }
        })
    }

    /// `a ≤ b` or `a < b`.
    pub(crate) fn compare(&mut self, a: TermId, b: TermId, order: Order) -> Checked<TermId> {
        let sum = self.linear(a).plus(&self.linear(b), Rational::from(-1))?;
        self.bound(&sum, order)
    }

    /// `a ≤ b`.
    pub(crate) fn at_most(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        self.compare(a, b, Order::AtMost)
    }

    /// `a < b`.
    pub(crate) fn below(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        self.compare(a, b, Order::Below)
    }

    /// `later − earlier ≤ most` of two time points, as a leaf of difference
    /// logic or its negation, or its truth where the two are one.
    pub(crate) fn within(&mut self, earlier: TermId, later: TermId, most: i128) -> Checked<TermId> {
        Ok(self.gaps_leaf(Gaps::of(earlier, later, most)?))
    }

    /// The term of a gap leaf at its polarity, or of its truth.
    fn gaps_leaf(&mut self, gaps: Compared<(Gaps, Polarity)>) -> TermId {
        match gaps {
            Compared::Truth(truth) => self.konst(truth),
            Compared::Reads((gaps, polarity)) => {
                let leaf = self.intern(Node::Within(Box::new(gaps)));
                if polarity.negated() {
                    self.not(leaf)
                } else {
                    leaf
                }
            }
        }
    }

    /// Whether two terms are one value, where the store knows it without a
    /// model: a term is itself, and two different constants are unlike.
    fn known_same(&self, a: TermId, b: TermId) -> Option<bool> {
        if a == b {
            return Some(true);
        }
        (self.is_constant(a) && self.is_constant(b)).then_some(false)
    }

    /// Whether two terms are one value, where what is written of them tells
    /// it: constants, ints, and sequences element by element.
    fn told_same(&self, a: TermId, b: TermId) -> Option<bool> {
        if let Some(known) = self.known_same(a, b) {
            return Some(known);
        }
        if let (Some(a), Some(b)) = (self.int_of(a), self.int_of(b)) {
            return Some(a == b);
        }
        let (xs, ys) = (self.written(a)?, self.written(b)?);
        if xs.len() != ys.len() {
            return Some(false);
        }
        all_same(xs, ys, |&x, &y| self.told_same(x, y))
    }

    /// The leaf of equality over two terms, whatever their sort.
    pub(crate) fn same_leaf(&mut self, a: TermId, b: TermId) -> TermId {
        if let Some(known) = self.known_same(a, b) {
            return self.konst(known);
        }
        self.intern(Node::Same(forms::Same(a.min(b), a.max(b))))
    }

    /// That two terms of one sort are one value, as their sort states it.
    pub(crate) fn same(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        if a == b {
            return Ok(self.konst(true));
        }
        Ok(match self.sort(a).0 {
            SortForm::Bool => self.iff(a, b),
            SortForm::Num(_) => {
                if let Some(folded) = self.same_listed_set_size(a, b)? {
                    return Ok(folded);
                }
                let (up, down) = (self.at_most(a, b)?, self.at_most(b, a)?);
                self.and([up, down])
            }
            SortForm::Time => {
                let (up, down) = (self.within(a, b, 0)?, self.within(b, a, 0)?);
                self.and([up, down])
            }
            SortForm::Seq(_) => self.same_seqs(a, b),
            SortForm::Any(_) => self.same_any(a, b)?,
            SortForm::Fin(_) | SortForm::Set(_) | SortForm::Char | SortForm::Map(_) => {
                self.same_leaf(a, b)
            }
        })
    }

    /// Canonical constructor equality: `Make(v1, a) = Make(v2, b)` folds to
    /// `false` for distinct variants and `⋀ a_i = b_i` for the same variant.
    fn same_any(&mut self, a: TermId, b: TermId) -> Checked<TermId> {
        let make = |t: TermId| {
            let app = self.app(t)?;
            let Symbol::Make(head) = app.head else {
                return None;
            };
            Some((head, app.args.to_vec()))
        };
        let (Some((h1, args1)), Some((h2, args2))) = (make(a), make(b)) else {
            return Ok(self.same_leaf(a, b));
        };
        if h1.place != h2.place {
            return Ok(self.konst(false));
        }
        if args1.len() != args2.len() {
            return Ok(self.same_leaf(a, b));
        }
        let mut parts = Vec::with_capacity(args1.len());
        for (x, y) in args1.into_iter().zip(args2) {
            parts.push(self.same(x, y)?);
        }
        Ok(self.and(parts))
    }

    /// Canonical literal set size equality: `size({x_0, ..., x_{k-1}}) = n`
    /// folds out-of-range counts to `false`, `n = 0` to `k = 0`, `n = 1 = k`
    /// to `true`, and `n = k <= 16` to pairwise distinctness `⋀ x_i ≠ x_j`.
    fn same_listed_set_size(&mut self, a: TermId, b: TermId) -> Checked<Option<TermId>> {
        let listed_of_size = |t: TermId| -> Option<Vec<TermId>> {
            let app = self.app(t)?;
            if !matches!(app.head, Symbol::Size) {
                return None;
            }
            let &[set] = &*app.args else {
                return None;
            };
            self.written_set(set).map(<[TermId]>::to_vec)
        };
        let (items, n) = if let (Some(items), Some(n)) = (listed_of_size(a), self.int_of(b)) {
            (items, n)
        } else if let (Some(n), Some(items)) = (self.int_of(a), listed_of_size(b)) {
            (items, n)
        } else {
            return Ok(None);
        };
        let k = i128::try_from(items.len()).unwrap_or(i128::MAX);
        if n < 0 || n > k {
            return Ok(Some(self.konst(false)));
        }
        if n == 0 {
            return Ok(Some(self.konst(items.is_empty())));
        }
        if n == 1 && items.len() == 1 {
            return Ok(Some(self.konst(true)));
        }
        if n == k && items.len() <= 16 {
            let mut distinct = Vec::new();
            for i in 0..items.len() {
                for j in (i + 1)..items.len() {
                    let eq = self.same(items[i], items[j])?;
                    distinct.push(self.not(eq));
                }
            }
            return Ok(Some(self.and(distinct)));
        }
        Ok(None)
    }

    /// That two sequences are one, with the elements written that both
    /// start or both end with taken off: two constants that differ there
    /// make them two.
    fn same_seqs(&mut self, a: TermId, b: TermId) -> TermId {
        let (Some((sort, _)), mut left, mut right) =
            (self.element_sort(a), self.pieces(a), self.pieces(b))
        else {
            return self.same_leaf(a, b);
        };
        let before = left.len() + right.len();
        for front in [true, false] {
            loop {
                let ends = if front {
                    (left.first(), right.first())
                } else {
                    (left.last(), right.last())
                };
                let (Some(&Piece::Element(x)), Some(&Piece::Element(y))) = ends else {
                    break;
                };
                match self.known_same(x, y) {
                    Some(false) => return self.konst(false),
                    None => break,
                    Some(true) => {}
                }
                if front {
                    left.remove(0);
                    right.remove(0);
                } else {
                    left.pop();
                    right.pop();
                }
            }
        }
        if left.len() + right.len() == before {
            return self.same_leaf(a, b);
        }
        let (a, b) = (self.joined(sort, &left), self.joined(sort, &right));
        self.same_leaf(a, b)
    }

    /// The sequence operation the term applies and its arguments, where it
    /// applies one.
    pub(crate) fn seq_app(&self, t: TermId) -> Option<(SeqOp, &[TermId])> {
        let app = self.app(t)?;
        let Symbol::Seq(seq) = app.head else {
            return None;
        };
        Some((seq.op, &app.args))
    }

    /// A sequence as the parts its joins and lists written are made of.
    fn pieces(&self, t: TermId) -> Vec<Piece> {
        if let Some((SeqOp::Moves(Moving::Join), args)) = self.seq_app(t) {
            args.iter().flat_map(|&part| self.pieces(part)).collect()
        } else if let Some(elements) = self.written(t) {
            elements.iter().map(|&x| Piece::Element(x)).collect()
        } else {
            vec![Piece::Whole(t)]
        }
    }

    /// Whether the parts of `part` stand in a row among those `whole` is
    /// joined from, whatever each part holds.
    pub(crate) fn is_joined_from(&self, whole: TermId, part: TermId) -> bool {
        let (whole, part) = (self.pieces(whole), self.pieces(part));
        part.is_empty() || whole.windows(part.len()).any(|run| run == part)
    }

    /// The parts of the joined sequence `t` that are neither joined nor written.
    pub(crate) fn unwritten_parts(&self, t: TermId) -> Vec<TermId> {
        let parts = self.pieces(t).into_iter().filter_map(|piece| match piece {
            Piece::Whole(part) => Some(part),
            Piece::Element(_) => None,
        });
        parts.collect()
    }

    /// The two sequences that `t` joins, where it is theirs joined.
    pub(crate) fn joins(&self, t: TermId) -> Option<[TermId; 2]> {
        match self.seq_app(t)? {
            (SeqOp::Moves(Moving::Join), &[a, b]) => Some([a, b]),
            _ => None,
        }
    }

    /// Whether `t` is joined as [`Self::joined_as`] joins its parts.
    pub(crate) fn is_flat(&self, t: TermId) -> bool {
        let Some((SeqOp::Moves(Moving::Join), &[a, b])) = self.seq_app(t) else {
            return true;
        };
        let ends_written = matches!(self.pieces(a).last(), Some(Piece::Element(_)));
        let is_joined = matches!(self.seq_app(b), Some((SeqOp::Moves(Moving::Join), _)));
        let runs_on = ends_written && self.written(b).is_some();
        !is_joined && !runs_on && self.is_flat(a)
    }

    /// The parts of the joined sequence `t` joined in order, each that `known`
    /// names in place as the sequence it is known to be.
    pub(crate) fn joined_as(
        &mut self,
        t: TermId,
        known: &[(TermId, TermId)],
    ) -> Result<TermId, Defect> {
        let (sort, _) = self.element_sort(t).ok_or(Defect::MISSHAPEN)?;
        let mut pieces = Vec::new();
        for piece in self.pieces(t) {
            let is = match piece {
                Piece::Whole(part) => known.iter().find(|(of, _)| *of == part),
                Piece::Element(_) => None,
            };
            match is {
                Some((_, is)) => pieces.extend(self.pieces(*is)),
                None => pieces.push(piece),
            }
        }
        Ok(self.joined(sort, &pieces))
    }

    /// Each term `t` is under one choice or another: itself, where it is no
    /// choice.
    pub(crate) fn choices(&self, t: TermId) -> Vec<TermId> {
        let mut out = Vec::new();
        let mut next = vec![t];
        while let Some(t) = next.pop() {
            match &self.get(t).node {
                Node::Ite(forms::Ite([_, then, other])) => next.extend([*other, *then]),
                _ if !out.contains(&t) => out.push(t),
                _ => {}
            }
        }
        out
    }

    /// The sequence of the sort that `pieces` make, joined in order.
    fn joined(&mut self, sort: SeqSort, pieces: &[Piece]) -> TermId {
        let mut out = self.listed(sort, &[]);
        let mut run = Vec::new();
        for &piece in pieces {
            match piece {
                Piece::Element(x) => run.push(x),
                Piece::Whole(t) => {
                    let written = self.listed(sort, &run);
                    out = self.join(sort, out, written);
                    out = self.join(sort, out, t);
                    run.clear();
                }
            }
        }
        let written = self.listed(sort, &run);
        self.join(sort, out, written)
    }

    /// That the finite term has the value: the leaf of equality with the
    /// value's term.
    pub(crate) fn is(&mut self, t: TermId, value: FinValue) -> TermId {
        let value = self.value(value);
        self.same_leaf(t, value)
    }

    /// The constant the term is, where it is one: a truth, a value of a
    /// finite sort or a char, each unlike every other.
    pub(crate) fn constant(&self, t: TermId) -> Option<ConstantValue> {
        if let Node::Constant(constant) = &self.get(t).node {
            Some(constant.0)
        } else {
            None
        }
    }

    /// Whether the term is a constant.
    pub(crate) fn is_constant(&self, t: TermId) -> bool {
        self.constant(t).is_some()
    }

    /// The int the term is, where it is one written.
    pub(crate) fn int_of(&self, t: TermId) -> Option<i128> {
        self.linear(t).constant_value()?.as_int()
    }

    pub(crate) fn char(&mut self, c: char) -> TermId {
        self.intern(constant(ConstantValue::Char(c)))
    }

    /// How many values the sort has, where a set of them could hold them
    /// all.
    pub(crate) fn count_of(&self, sort: Sort) -> Option<i128> {
        match sort.0 {
            SortForm::Bool => Some(2),
            SortForm::Fin(sort) => Some(i128::from(sort.size.get())),
            SortForm::Set(s) => {
                let members = self.count_of(self.member_of(s))?;
                1i128.checked_shl(u32::try_from(members).ok()?)
            }
            SortForm::Num(_)
            | SortForm::Any(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_)
            | SortForm::Time => None,
        }
    }

    /// The set the operation makes of `args`, each of the set sort, applying
    /// canonical algebraic identities for listed and combined sets.
    pub(crate) fn set_op(&mut self, op: SetOp, args: &[TermId]) -> TermId {
        match op {
            SetOp::Listed(_) => {
                let mut items = args.to_vec();
                items.sort_unstable();
                items.dedup();
                self.intern(applied(Symbol::Set(op), items.into()))
            }
            SetOp::Combined(how) => {
                if let &[a, b] = args
                    && let Some((sort, _)) = self.member_sort(a)
                {
                    let a_items = self.written_set(a).map(<[TermId]>::to_vec);
                    let b_items = self.written_set(b).map(<[TermId]>::to_vec);
                    match how {
                        Combine::Union => {
                            if a == b || b_items.as_deref() == Some(&[]) {
                                return a;
                            }
                            if a_items.as_deref() == Some(&[]) {
                                return b;
                            }
                            if let (Some(mut xs), Some(ys)) = (a_items, b_items) {
                                xs.extend(ys);
                                return self.set_op(SetOp::listed(sort), &xs);
                            }
                        }
                        Combine::Inter => {
                            if a == b || a_items.as_deref() == Some(&[]) {
                                return a;
                            }
                            if b_items.as_deref() == Some(&[]) {
                                return b;
                            }
                        }
                        Combine::Without => {
                            if a == b {
                                return self.set_op(SetOp::listed(sort), &[]);
                            }
                            if a_items.as_deref() == Some(&[]) || b_items.as_deref() == Some(&[]) {
                                return a;
                            }
                        }
                    }
                }
                self.intern(applied(Symbol::Set(op), args.into()))
            }
            SetOp::Range(_) => self.intern(applied(Symbol::Set(op), args.into())),
        }
    }

    /// The sequence of the sort with the elements written.
    pub(crate) fn listed(&mut self, sort: SeqSort, elements: &[TermId]) -> TermId {
        self.intern(applied(seq_head(sort, SeqOp::Listed), elements.into()))
    }

    /// The elements of a sequence written, where it is one.
    pub(crate) fn written(&self, t: TermId) -> Option<&[TermId]> {
        let (SeqOp::Listed, elements) = self.seq_app(t)? else {
            return None;
        };
        Some(elements)
    }

    /// The members of a set written, where it is one.
    pub(crate) fn written_set(&self, t: TermId) -> Option<&[TermId]> {
        let app = self.app(t)?;
        let Symbol::Set(SetOp::Listed(_)) = app.head else {
            return None;
        };
        Some(&app.args)
    }

    /// The text written, as a sequence of chars.
    pub(crate) fn text(&mut self, sort: SeqSort, text: &str) -> TermId {
        let chars: Vec<TermId> = text.chars().map(|c| self.char(c)).collect();
        self.listed(sort, &chars)
    }

    /// The sequence operation on `args`, the first a sequence, each of the
    /// sort the operation takes at its place.
    pub(crate) fn seq_op(&mut self, op: SeqOp, args: &[TermId]) -> Result<TermId, Error> {
        let (sort, element) = args
            .first()
            .and_then(|&a| self.element_sort(a))
            .ok_or(Error::WRONG_SORT)?;
        let fits = |store: &Store<K>, at: usize, want: Sort| {
            args.get(at).is_some_and(|&a| store.sort(a).fits(want))
        };
        // The sort argument 1 is of, where the operation reads a place or a
        // second sequence there.
        let second = if op.reads_place() {
            Some(Sort::INT)
        } else if op.reads_second() {
            Some(of_form(SortForm::Seq(sort)))
        } else {
            None
        };
        let shape = second.is_none_or(|want| fits(self, 1, want))
            && match op {
                SeqOp::Moves(Moving::Join | Moving::Take | Moving::Drop)
                | SeqOp::Contains
                | SeqOp::At => args.len() == 2,
                SeqOp::Moves(Moving::Replace | Moving::Insert) => {
                    args.len() == 3 && fits(self, 2, element)
                }
                SeqOp::Index | SeqOp::LastIndex | SeqOp::TrimEnd => {
                    args.len() == 2 && fits(self, 1, element)
                }
                SeqOp::Length => args.len() == 1,
                SeqOp::Moves(Moving::Singly(outer)) => {
                    args.len() == 1 && self.element_of(outer) == of_form(SortForm::Seq(sort))
                }
                SeqOp::Members(set) => args.len() == 1 && self.member_of(set) == element,
                SeqOp::Flatten(inner) => {
                    args.len() == 1 && element == of_form(SortForm::Seq(inner))
                }
                SeqOp::Listed => false,
            };
        if !shape {
            return Err(Error::WRONG_SORT);
        }
        Ok(self.seq_built(sort, op, args))
    }

    /// The sequence operation on `args`, the first of the sequence sort
    /// and each of the sort the operation takes at its place, folded where
    /// the sequences it reads are written and the places are ints written.
    pub(crate) fn seq_built(&mut self, sort: SeqSort, op: SeqOp, args: &[TermId]) -> TermId {
        let first = self.written(args[0]).map(<[TermId]>::to_vec);
        let n = op.reads_place().then(|| self.int_of(args[1])).flatten();
        let ys = op
            .reads_second()
            .then(|| self.written(args[1]).map(<[TermId]>::to_vec))
            .flatten();
        let folded = match (op, first, ys) {
            // Joining no elements is the other sequence, written or not.
            (SeqOp::Moves(Moving::Join), Some(xs), _) if xs.is_empty() => Some(args[1]),
            (SeqOp::Moves(Moving::Join), _, Some(ys)) if ys.is_empty() => Some(args[0]),
            (SeqOp::Contains, _, _) if self.is_joined_from(args[0], args[1]) => {
                Some(self.konst(true))
            }
            (SeqOp::Moves(Moving::Singly(outer)), Some(xs), _) => {
                let each: Vec<TermId> = xs.iter().map(|x| self.listed(sort, &[*x])).collect();
                Some(self.listed(outer, &each))
            }
            // What is joined is read part by part.
            (SeqOp::Moves(Moving::Singly(outer)), None, _)
                if let Some((SeqOp::Moves(Moving::Join), &[a, b])) = self.seq_app(args[0]) =>
            {
                let [a, b] = [a, b].map(|part| self.seq_built(sort, op, &[part]));
                Some(self.join(outer, a, b))
            }
            (SeqOp::Flatten(inner), Some(xs), _) => match xs.as_slice() {
                [] => Some(self.listed(inner, &[])),
                [only] => Some(*only),
                _ => {
                    let mut all = Vec::new();
                    let mut concrete = true;
                    for &item in &xs {
                        if let Some(items) = self.written(item) {
                            all.extend_from_slice(items);
                        } else {
                            concrete = false;
                            break;
                        }
                    }
                    concrete.then(|| self.listed(inner, &all))
                }
            },
            (op, Some(xs), ys) => {
                let beside = Beside {
                    place: n,
                    second: ys.as_deref(),
                    element: args.get(1).filter(|_| op.reads_element()),
                };
                let folded = op.folded(&xs, &beside, |&a, &b| self.told_same(a, b));
                folded.and_then(|folded| match folded {
                    Folded::Elements(each) => Some(self.listed(sort, &each)),
                    Folded::Element(one) => Some(one),
                    Folded::Length(count) => i128::try_from(count).ok().map(|n| self.int(n)),
                    Folded::Place(at) => {
                        at.map_or(Ok(-1), i128::try_from).ok().map(|n| self.int(n))
                    }
                    Folded::Truth(holds) => Some(self.konst(holds)),
                    Folded::Members(set, each) => Some(self.set_op(SetOp::listed(set), &each)),
                })
            }
            (_, None, _) => None,
        };
        folded.unwrap_or_else(|| self.intern(applied(seq_head(sort, op), args.into())))
    }

    /// What of the base-ten text of an int the operation gives of `of`, over
    /// the text sort: the text itself, folded where the int is written.
    pub(crate) fn decimal_built(&mut self, text: SeqSort, op: DecimalOp, of: TermId) -> TermId {
        if op == DecimalOp::Text
            && let Some(written) = self.int_of(of)
        {
            return self.text(text, &written.to_string());
        }
        let head = Symbol::Decimal(DecimalHead { text, op });
        self.intern(applied(head, [of].into()))
    }

    /// `a`'s elements, then `b`'s, of two sequences of the sort.
    pub(crate) fn join(&mut self, sort: SeqSort, a: TermId, b: TermId) -> TermId {
        self.seq_built(sort, SeqOp::Moves(Moving::Join), &[a, b])
    }

    /// The length of the sequence, where its term was built.
    pub(crate) fn length_of(&self, seq: TermId) -> Option<TermId> {
        let (sort, _) = self.element_sort(seq)?;
        let length = applied(seq_head(sort, SeqOp::Length), Box::new([seq]));
        self.index.get(&length).copied()
    }

    /// The map of the sort with no key.
    pub(crate) fn empty_map(&mut self, sort: MapSort) -> TermId {
        let head = Symbol::Map(MapHead {
            sort,
            op: MapOp::Empty,
        });
        self.intern(applied(head, Box::new([])))
    }

    /// The set of the keys of a map of the sort: none of the empty map.
    pub(crate) fn keys(&mut self, sort: MapSort, map: TermId) -> TermId {
        let set = self.set_sort(self.entries_of(sort).0);
        let empty = (self.app(map)).is_some_and(|app| {
            matches!(
                app.head,
                Symbol::Map(MapHead {
                    op: MapOp::Empty,
                    ..
                })
            )
        });
        if empty {
            return self.set_op(SetOp::listed(set), &[]);
        }
        let head = Symbol::Map(MapHead {
            sort,
            op: MapOp::Keys(set),
        });
        self.intern(applied(head, Box::new([map])))
    }

    /// What a map of the sort holds under the key.
    pub(crate) fn get_at(
        &mut self,
        sort: MapSort,
        map: TermId,
        key: TermId,
    ) -> Result<TermId, Error> {
        if !self.sort(key).fits(self.entries_of(sort).0) {
            return Err(Error::WRONG_SORT);
        }
        let head = Symbol::Map(MapHead {
            sort,
            op: MapOp::Get,
        });
        Ok(self.intern(applied(head, Box::new([map, key]))))
    }

    /// Whether the arguments fit the parameters: one for each, each of a
    /// sort that stands where its parameter's is asked.
    pub(crate) fn fits(&self, takes: &[Sort], args: &[TermId]) -> Result<(), Error> {
        if takes.len() != args.len() {
            return Err(Error::WRONG_COUNT);
        }
        if !(args.iter().zip(takes)).all(|(&a, &want)| self.sort(a).fits(want)) {
            return Err(Error::WRONG_SORT);
        }
        Ok(())
    }

    /// The value of the data sort the variant at the place makes of
    /// `fields`.
    pub(crate) fn make(
        &mut self,
        sort: AnySort,
        variant: usize,
        fields: &[TermId],
    ) -> Result<TermId, Error> {
        let reads = (self.data.get(&sort))
            .and_then(|data| data.variants().get(variant))
            .ok_or(Error::NO_VARIANT)?;
        let takes: Vec<Sort> = reads
            .iter()
            .map(|read| self.function(*read).result)
            .collect();
        self.fits(&takes, fields)?;
        let head = Symbol::Make(MakeHead {
            sort,
            place: variant,
        });
        Ok(self.intern(applied(head, fields.into())))
    }

    /// The term that gives a value of the data sort's variant at `place` as
    /// its tag gives it: a truth of two variants, the value of the tag's
    /// finite sort of more. None of a record, or a place the tag gives no
    /// value at.
    pub(crate) fn variant_tag(&mut self, data: &Data, place: usize) -> Option<TermId> {
        match data {
            Data::Record(_) => None,
            Data::Either { .. } => Some(self.konst(place == 1)),
            Data::Tagged { tag, .. } => {
                let index = u32::try_from(place).ok()?;
                let value = tag.result().value(index)?;
                Some(self.value(value))
            }
        }
    }

    pub(crate) fn apply(&mut self, f: FnSym, args: &[TermId]) -> Result<TermId, Error> {
        self.fits(&self.function(f).takes, args)?;
        Ok(self.intern(applied(Symbol::Fn(f), args.into())))
    }

    /// That `member` is in a set of the sort.
    pub(crate) fn member(
        &mut self,
        sort: SetSort,
        member: TermId,
        set: TermId,
    ) -> Result<TermId, Error> {
        if self.sort(member).fits(self.member_of(sort)) {
            if self.written_set(set).is_some_and(<[TermId]>::is_empty) {
                return Ok(self.konst(false));
            }
            Ok(self.in_set(member, set))
        } else {
            Err(Error::WRONG_SORT)
        }
    }

    /// Membership of a term already known to be of the set's member sort.
    pub(crate) fn in_set(&mut self, member: TermId, set: TermId) -> TermId {
        self.intern(applied(Symbol::Member, Box::new([member, set])))
    }

    pub(crate) fn every(&mut self, set: TermId, var: TermId, body: TermId) -> TermId {
        if self.truth_of(body) == Some(true)
            || self.written_set(set).is_some_and(<[TermId]>::is_empty)
        {
            return self.konst(true);
        }
        self.intern(Node::Every(forms::Every { set, var, body }))
    }

    pub(crate) fn size(&mut self, set: TermId) -> TermId {
        if let Some(items) = self.written_set(set) {
            match items.len() {
                0 => return self.int(0),
                1 => return self.int(1),
                _ => {}
            }
        }
        self.intern(applied(Symbol::Size, Box::new([set])))
    }

    pub(crate) fn witness(&mut self, sort: Sort, of: TermId, at: Chosen) -> TermId {
        self.intern(Node::Own(forms::Own(Owned::Witness(sort, of, at))))
    }

    /// The int as a term.
    pub(crate) fn int(&mut self, n: i128) -> TermId {
        self.num(Linear::constant(Rational::from(n)))
    }

    /// `sum` with each term it reads rewritten as `how` says.
    fn rewrite_sum<R: Rewrite<K>>(&mut self, sum: &Linear, how: &mut R) -> Checked<Linear> {
        let mut out = Linear::constant(sum.k());
        for (v, c) in sum.terms() {
            let part = self.rewrite(v.id, how)?;
            out = out.plus(&self.linear(part), c)?;
        }
        Ok(out)
    }

    /// `t` with `with` put in for the variable `var`, bound or not. `with`
    /// is of the variable's sort, so each rebuilt term is sorted as the one
    /// it stands for.
    pub(crate) fn subst(&mut self, t: TermId, var: TermId, with: TermId) -> Checked<TermId> {
        let done = HashMap::new();
        self.rewrite(t, &mut Subst { var, with, done })
    }

    /// `t` rebuilt as `how` says, each term once however many terms read it.
    fn rewrite<R: Rewrite<K>>(&mut self, t: TermId, how: &mut R) -> Checked<TermId> {
        if let Some(whole) = how.whole(self, t) {
            return Ok(whole);
        }
        if let Some(&done) = how.done().get(&t) {
            return Ok(done);
        }
        let rebuilt = self.rebuilt(t, how)?;
        how.done().insert(t, rebuilt);
        if let Some(&app) = self.defines.get(&t) {
            let app = self.rewrite(app, how)?;
            self.note_definition(app, rebuilt);
        }
        Ok(rebuilt)
    }

    /// `t` with its parts rewritten, each by the constructor that folds it,
    /// so each rebuilt term is sorted as its parts now are.
    fn rebuilt<R: Rewrite<K>>(&mut self, t: TermId, how: &mut R) -> Checked<TermId> {
        let each = |store: &mut Store<K>, how: &mut R, parts: &[TermId]| -> Checked<Vec<TermId>> {
            parts.iter().map(|&p| store.rewrite(p, how)).collect()
        };
        Ok(match self.get(t).node.clone() {
            Node::Constant(_) | Node::Local(_) | Node::Own(_) => t,
            Node::Not(forms::Not(x)) => {
                let x = self.rewrite(x, how)?;
                self.not(x)
            }
            Node::And(forms::And(ps)) => {
                let ps = each(self, how, &ps)?;
                self.and(ps)
            }
            Node::Or(forms::Or(ps)) => {
                let ps = each(self, how, &ps)?;
                self.or(ps)
            }
            Node::Sum(forms::Sum(sum)) => {
                let sum = self.rewrite_sum(&sum, how)?;
                self.num(sum)
            }
            Node::Product(forms::Product(a, b)) => {
                let ps = each(self, how, &[a, b])?;
                self.product(ps[0], ps[1])?.id
            }
            Node::AtMost(forms::AtMost(sides)) => {
                let (sum, order) = sides.linear()?;
                let sum = self.rewrite_sum(&sum, how)?;
                self.bound(&sum, order)?
            }
            Node::Within(gaps) => {
                let held = gaps.said(true);
                let ps = each(self, how, &held.points())?;
                let rebuilt = held.over(ps[0], ps[1])?;
                self.gaps_leaf(rebuilt)
            }
            Node::Same(forms::Same(a, b)) => {
                let ps = each(self, how, &[a, b])?;
                self.same(ps[0], ps[1])?
            }
            Node::Ite(forms::Ite(parts)) => {
                let ps = each(self, how, &parts)?;
                self.ite(ps[0], ps[1], ps[2])
            }
            Node::App(forms::App { head, args }) => {
                let args = each(self, how, &args)?;
                if let Symbol::Fn(f) = head {
                    if let Some(spec) = self.seq_count_of(f)
                        && let &[seq] = args.as_slice()
                        && let SortForm::Seq(seq_sort) = self.sort(seq).0
                    {
                        let var = self.rewrite(spec.var, how)?;
                        let pred = self.rewrite(spec.pred, how)?;
                        let func = self.seq_count_fn(seq_sort, var, pred);
                        return Ok(self.seq_count_apply(func, seq));
                    }
                    if let Some((old_var, old_pred)) = self.set_filters.get(&f).copied()
                        && let &[set] = args.as_slice()
                        && let SortForm::Set(set_sort) = self.sort(set).0
                    {
                        let var = self.rewrite(old_var, how)?;
                        let pred = self.rewrite(old_pred, how)?;
                        let func = self.set_filter_fn(set_sort, var, pred);
                        return Ok(self.set_filter_apply(func, set));
                    }
                }
                let head = how.head(self, head);
                // An operation on a written sequence folds here as where it
                // is first built.
                if let Symbol::Seq(seq) = head
                    && seq.op != SeqOp::Listed
                {
                    return Ok(self.seq_built(seq.sort, seq.op, &args));
                }
                self.intern(Node::App(forms::App {
                    head,
                    args: args.into(),
                }))
            }
            Node::Every(forms::Every { set, var, body }) => {
                let ps = each(self, how, &[set, var, body])?;
                self.every(ps[0], ps[1], ps[2])
            }
            Node::Forall(forms::Forall {
                params,
                vars,
                body,
                triggers,
                unfolds,
            }) => {
                let body = self.rewrite(body, how)?;
                let mut each_trigger = Vec::with_capacity(triggers.len());
                for trigger in &triggers {
                    each_trigger.push(each(self, how, trigger)?.into());
                }
                self.forall(params, vars, body, each_trigger.into(), unfolds)
            }
        })
    }

    pub(crate) fn forall(
        &mut self,
        params: Box<[AnySort]>,
        vars: Box<[TermId]>,
        body: TermId,
        triggers: Box<[Box<[TermId]>]>,
        unfolds: Unfolds,
    ) -> TermId {
        self.intern(Node::Forall(forms::Forall {
            params,
            vars,
            body,
            triggers,
            unfolds,
        }))
    }

    /// What `every`, which is of each value of a type, says, as laws of its variable and
    /// of those of each such statement right inside it. A part that states what an
    /// application is, wherever it stands in them, is a law of its own over what it
    /// reads, told where that application is. The rest is one law, told where a call
    /// that reads each variable is. None where the rest has no such call.
    pub(crate) fn laws_over_types(&mut self, every: TermId) -> Option<Vec<TermId>> {
        let (mut over, mut unless, mut says) = (Vec::new(), Vec::new(), every);
        loop {
            if let Some((one, body)) = self.of_each_value(says) {
                over.push(one);
                says = body;
                continue;
            }
            let Node::Or(forms::Or(parts)) = &self.get(says).node else {
                break;
            };
            let mut parts = parts.to_vec();
            let of_a_type = |&part: &TermId| self.is_of_each_value(part);
            let Some(at) = parts.iter().position(of_a_type) else {
                break;
            };
            says = parts.remove(at);
            unless.extend(parts);
        }
        if over.is_empty() {
            return None;
        }
        let mut laws = Vec::new();
        let rest = self.but_definitions(says, &mut over, &unless, &mut laws);
        if self.truth_of(rest) != Some(true) {
            let reads: Vec<usize> = over.iter().map(|one| one.at).collect();
            let triggers =
                (self.triggers_of(rest, &reads)).or_else(|| self.triggers_of(says, &reads))?;
            unless.push(rest);
            laws.push(self.law_over(&over, unless, triggers));
        }
        Some(laws)
    }

    /// Whether `t` says something of each value of a type.
    fn is_of_each_value(&self, t: TermId) -> bool {
        matches!(&self.get(t).node, Node::Every(one) if self.universes.contains_key(&one.set))
    }

    /// The variable of a statement of each value of a type, and what it says of it.
    fn of_each_value(&mut self, t: TermId) -> Option<(OverType, TermId)> {
        let Node::Every(forms::Every { set, var, body }) = self.get(t).node else {
            return None;
        };
        let univ = self.universe_of(set)?;
        let given = self.subst(univ.given, univ.var, var).ok()?;
        let holds = self.subst(univ.holds, univ.var, var).ok()?;
        let meets_it = self.and([given, holds]);
        let is_member = self.in_set(var, set);
        let is_of_type = self.or([is_member, meets_it]);
        let at = self.local_of(var)?;
        let is_none = self.not(is_of_type);
        Some((OverType { var, at, is_none }, body))
    }

    /// `says` without the parts that state what an application is, each of which is put
    /// in `laws`. What an application is holds at any values, so such a law is over the
    /// variables it reads alone.
    fn but_definitions(
        &mut self,
        says: TermId,
        over: &mut Vec<OverType>,
        unless: &[TermId],
        laws: &mut Vec<TermId>,
    ) -> TermId {
        let mut rest = Vec::new();
        for part in self.conjuncts(says) {
            if let Some((one, body)) = self.of_each_value(part) {
                over.push(one);
                let body = self.but_definitions(body, over, unless, laws);
                over.pop();
                if let Node::Every(forms::Every { set, var, .. }) = self.get(part).node {
                    rest.push(self.every(set, var, body));
                }
                continue;
            }
            let Some(&app) = self.defines.get(&part) else {
                rest.push(part);
                continue;
            };
            let is_read =
                |at: usize| (unless.iter().chain([&part])).any(|&t| self.get(t).free.contains(&at));
            let read: Vec<OverType> = over.iter().copied().filter(|one| is_read(one.at)).collect();
            if read.iter().any(|one| !self.get(app).free.contains(&one.at)) {
                rest.push(part);
                continue;
            }
            let says = unless.iter().copied().chain([part]).collect();
            laws.push(self.law_over(&read, says, vec![Box::from([app])]));
        }
        self.and(rest)
    }

    /// That one of `says` holds of each values of the types `over` is of, told where a
    /// trigger is. The bare truth where it is over none.
    fn law_over(
        &mut self,
        over: &[OverType],
        says: Vec<TermId>,
        triggers: Vec<Box<[TermId]>>,
    ) -> TermId {
        let body = self.or(over.iter().map(|one| one.is_none).chain(says));
        if over.is_empty() {
            return body;
        }
        let vars = over.iter().map(|one| one.var).collect();
        self.forall([].into(), vars, body, triggers.into(), Unfolds::Said)
    }

    /// Each call in `says` that reads every variable of `reads`, or where none does, a
    /// few calls that do together. None where no calls do.
    fn triggers_of(&self, says: TermId, reads: &[usize]) -> Option<Vec<Box<[TermId]>>> {
        let calls = self.calls_of(says, reads);
        let of_all = |t: TermId| reads.iter().all(|at| self.get(t).free.contains(at));
        let mut triggers: Vec<Box<[TermId]>> = (calls.iter())
            .filter(|&&call| of_all(call))
            .map(|&call| Box::from([call]))
            .collect();
        if triggers.is_empty() {
            let (mut left, mut some) = (reads.to_vec(), Vec::new());
            for call in calls {
                let had = left.len();
                left.retain(|at| !self.get(call).free.contains(at));
                if left.len() < had {
                    some.push(call);
                }
            }
            if !left.is_empty() {
                return None;
            }
            triggers.push(some.into());
        }
        Some(triggers)
    }

    /// The arguments of the triggers of `law` that read no variable.
    pub(crate) fn fixed_in_triggers(&self, law: &forms::Forall) -> Vec<TermId> {
        let calls = law
            .triggers
            .iter()
            .flatten()
            .filter_map(|&call| self.app(call));
        let parts = calls.flat_map(|app| app.args().iter().copied());
        parts
            .filter(|&part| self.get(part).free.is_empty())
            .collect()
    }

    /// The calls in `t` that read a variable of `reads` and none bound inside `t`,
    /// but for those that read no more of them than a call inside does.
    fn calls_of(&self, t: TermId, reads: &[usize]) -> Vec<TermId> {
        let (mut calls, mut seen, mut todo) = (Vec::new(), HashSet::new(), vec![t]);
        while let Some(t) = todo.pop() {
            if !seen.insert(t) {
                continue;
            }
            let Entry { node, free, .. } = self.get(t);
            todo.extend(Self::parts(node));
            let is_call = matches!(node, Node::App(app) if matches!(app.head(), Symbol::Fn(_)));
            if is_call && !free.is_empty() && free.iter().all(|at| reads.contains(at)) {
                calls.push(t);
            }
        }
        let inside = |of: TermId, call: TermId| {
            let (mut seen, mut todo) = (HashSet::new(), Self::parts(&self.get(of).node));
            while let Some(t) = todo.pop() {
                if t == call {
                    return true;
                }
                if seen.insert(t) {
                    todo.extend(Self::parts(&self.get(t).node));
                }
            }
            false
        };
        let least = |&of: &TermId| {
            !(calls.iter()).any(|&call| {
                let (all, some) = (&self.get(of).free, &self.get(call).free);
                call != of && all == some && inside(of, call)
            })
        };
        calls.iter().copied().filter(least).collect()
    }

    /// A family unlike every other.
    pub(crate) fn family(&mut self) -> Family {
        self.families += 1;
        Family::new(self.families)
    }

    /// The one function of `family` that takes `takes` and gives `result`.
    pub(crate) fn function_at(&mut self, family: Family, takes: &[Sort], result: Sort) -> FnSym {
        let found = self
            .fns
            .iter()
            .position(|one| one.family == family && *one.takes == *takes && one.result == result);
        let at = found.unwrap_or_else(|| {
            self.fns.push(Function {
                family,
                takes: takes.into(),
                result,
                computed: false,
            });
            self.fns.len() - 1
        });
        FnSym::new(at, result)
    }

    /// Marks the function as one whose value the caller computes.
    pub(crate) fn compute(&mut self, f: FnSym) {
        self.fns[f.at].computed = true;
    }

    /// Whether the caller computes the function's value.
    pub(crate) fn computes(&self, f: FnSym) -> bool {
        self.function(f).computed
    }

    /// Holds `defines` of the application `app`, with what was held of it
    /// before.
    pub(crate) fn hold_back(&mut self, app: TermId, defines: TermId) {
        let defines = match self.held.get(&app) {
            Some(&before) => self.and([before, defines]),
            None => defines,
        };
        self.held.insert(app, defines);
    }

    /// What is held of the application `app`, where something is.
    pub(crate) fn held(&self, app: TermId) -> Option<TermId> {
        self.held.get(&app).copied()
    }

    /// How many applications have a held definition.
    pub(crate) fn held_count(&self) -> usize {
        self.held.len()
    }

    /// Whether the two heads apply functions of one family, or are one
    /// head. An operation of a sort over a parameter matches it at any
    /// sort.
    pub(crate) fn one_head(&self, head: Symbol, other: Symbol) -> bool {
        match (head, other) {
            (Symbol::Fn(f), Symbol::Fn(g)) => self.function(f).family == self.function(g).family,
            (Symbol::Set(a), Symbol::Set(b)) => match (a, b) {
                (SetOp::Combined(a), SetOp::Combined(b)) => a == b,
                (a, b) => std::mem::discriminant(&a) == std::mem::discriminant(&b),
            },
            (Symbol::Seq(a), Symbol::Seq(b)) => match (a.op, b.op) {
                (SeqOp::Moves(a), SeqOp::Moves(b)) => a == b,
                (a, b) => std::mem::discriminant(&a) == std::mem::discriminant(&b),
            },
            (Symbol::Map(a), Symbol::Map(b)) => {
                std::mem::discriminant(&a.op) == std::mem::discriminant(&b.op)
            }
            (Symbol::Make(a), Symbol::Make(b)) => {
                a.place == b.place
                    && (a.sort == b.sort || self.one_form(Sort::from(a.sort), Sort::from(b.sort)))
            }
            _ => head == other,
        }
    }

    /// Whether a term writes `value`, of `sort`, out: a truth, a number, a
    /// value of a finite sort, a char, a sequence or a set of such, or a
    /// data value made of such. A value of an opaque sort or a map is
    /// written by none.
    pub(crate) fn writes_value(&self, value: &Value, sort: Sort) -> bool {
        write(&mut WriteCheck(self, &Names::new()), value, sort).is_some()
    }

    /// The term that writes `value`, of `sort`, out, where one does
    /// ([`Store::writes_value`]). Nothing is built where none does.
    pub(crate) fn value_term(&mut self, value: &Value, sort: Sort) -> Option<TermId> {
        self.named_term(value, sort, &Names::new())
    }

    /// The same, where a value of `names` is written by its name.
    pub(crate) fn named_term(
        &mut self,
        value: &Value,
        sort: Sort,
        names: &Names,
    ) -> Option<TermId> {
        write(&mut WriteCheck(self, names), value, sort)?;
        write(&mut WriteBuild(self, names), value, sort)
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
        self.whole_below(value, sort, &mut Vec::new(), row)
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
        let mut whole = |value, sort| self.whole_below(value, sort, above, row);
        match (sort.0, value) {
            (SortForm::Any(_), value @ Value::Any(_)) => {
                let Some(data) = self.data(sort) else {
                    return value;
                };
                if above.iter().any(|(s, v)| *s == sort && *v == value) {
                    return self.finite(sort, &mut Vec::new()).unwrap_or(value);
                }
                let Some((place, read)) = data.reading(|f| row(f, &value)).variant else {
                    return value;
                };
                above.push((sort, value));
                let fields = (read.into_iter())
                    .map(|(f, at)| self.whole_below(at, self.function(f).result, above, row))
                    .collect();
                above.pop();
                Value::Data(DataValue {
                    variant: place,
                    fields,
                })
            }
            (SortForm::Set(set), Value::Set(members)) => {
                let of = self.member_of(set);
                Value::Set(members.into_iter().map(|one| whole(one, of)).collect())
            }
            (SortForm::Seq(seq), Value::Seq(elements)) => {
                let of = self.element_of(seq);
                Value::Seq(elements.into_iter().map(|one| whole(one, of)).collect())
            }
            (SortForm::Map(map), Value::Map(pairs)) => {
                let (key, held) = self.entries_of(map);
                Value::Map(
                    (pairs.into_iter())
                        .map(|(k, v)| (whole(k, key), whole(v, held)))
                        .collect(),
                )
            }
            (_, value) => value,
        }
    }

    /// The first finite value of `sort` made outside the data sorts
    /// `within`: of a data sort, its first variant with such a value of
    /// each field, and of any other sort, its default. None where it has
    /// none.
    fn finite(&self, sort: Sort, within: &mut Vec<Sort>) -> Option<Value> {
        let Some(data) = self.data(sort) else {
            return Some(Value::default(sort));
        };
        if within.contains(&sort) {
            return None;
        }
        within.push(sort);
        let found = (data.variants().iter().enumerate()).find_map(|(place, fields)| {
            let fields = (fields.iter())
                .map(|f| self.finite(self.function(*f).result, within))
                .collect::<Option<Vec<_>>>()?;
            Some(Value::Data(DataValue {
                variant: place,
                fields,
            }))
        });
        within.pop();
        found
    }

    /// The one sort of the sets of `member`.
    pub(crate) fn set_sort(&mut self, member: Sort) -> SetSort {
        let found = self.set_sorts.iter().position(|one| *one == member);
        SetSort::new(found.unwrap_or_else(|| {
            self.set_sorts.push(member);
            self.set_sorts.len() - 1
        }))
    }

    /// The one sort of the sequences of `member`.
    pub(crate) fn seq_sort(&mut self, member: Sort) -> SeqSort {
        let found = self.seq_sorts.iter().position(|one| *one == member);
        SeqSort::new(found.unwrap_or_else(|| {
            self.seq_sorts.push(member);
            self.seq_sorts.len() - 1
        }))
    }

    /// The one sort of the maps of `key` to `value`.
    pub(crate) fn map_sort(&mut self, key: Sort, value: Sort) -> MapSort {
        let found = self.map_sorts.iter().position(|one| *one == (key, value));
        MapSort::new(found.unwrap_or_else(|| {
            self.map_sorts.push((key, value));
            self.map_sorts.len() - 1
        }))
    }

    /// The sorts a sort is made of: a set's or a sequence's members, a
    /// map's keys and values, the sorts a data family's sort is at. Any
    /// other has none.
    fn sort_parts(&self, sort: Sort) -> Vec<Sort> {
        match sort.0 {
            SortForm::Set(set) => vec![self.member_of(set)],
            SortForm::Seq(seq) => vec![self.element_of(seq)],
            SortForm::Map(map) => {
                let (key, value) = self.entries_of(map);
                vec![key, value]
            }
            SortForm::Any(any) => {
                (self.data_form(any)).map_or_else(Vec::new, |(_, parts)| parts.to_vec())
            }
            SortForm::Bool
            | SortForm::Num(_)
            | SortForm::Fin(_)
            | SortForm::Char
            | SortForm::Time => Vec::new(),
        }
    }

    /// The sort of the form of `sort` made of `parts` in its place.
    fn with_parts(&mut self, sort: Sort, parts: &[Sort]) -> Sort {
        match (sort.0, parts) {
            (SortForm::Set(_), &[member]) => of_form(SortForm::Set(self.set_sort(member))),
            (SortForm::Seq(_), &[member]) => of_form(SortForm::Seq(self.seq_sort(member))),
            (SortForm::Map(_), &[key, value]) => of_form(SortForm::Map(self.map_sort(key, value))),
            (SortForm::Any(any), _) => match self.data_form(any).map(|(family, _)| *family) {
                Some(family) => Sort::from(self.family_at(family, parts.into())),
                None => sort,
            },
            _ => sort,
        }
    }

    /// Whether two sorts are of one form: both sets, both maps, or both of
    /// one data family.
    pub(crate) fn one_form(&self, a: Sort, b: Sort) -> bool {
        match (a.0, b.0) {
            (SortForm::Any(a), SortForm::Any(b)) => {
                let family = |one| self.data_form(one).map(|(family, _)| *family);
                family(a).is_some() && family(a) == family(b)
            }
            _ => std::mem::discriminant(&a.0) == std::mem::discriminant(&b.0),
        }
    }

    /// Whether `sort` is, or is made of, one of `params`.
    fn mentions(&self, sort: Sort, params: &[AnySort]) -> bool {
        sort.param_in(params).is_some()
            || (self.sort_parts(sort).into_iter()).any(|part| self.mentions(part, params))
    }

    /// Sets `sort` apart: where it is a family's at its parameters, every sort
    /// of the family.
    pub(crate) fn set_apart(&mut self, sort: AnySort) {
        self.set_apart.insert(sort);
    }

    /// Has the parameter `param` of a law stand for no sort set apart.
    pub(crate) fn keep_apart(&mut self, param: AnySort) {
        self.kept_apart.insert(param);
    }

    /// Marks the family whose sort at its parameters is `family` as one whose sorts hold each
    /// value of each sort they are at.
    pub(crate) fn set_union(&mut self, family: AnySort) {
        self.unions.insert(family);
    }

    /// Has the parameter `param` of a law stand for no sort that may share a value with `sort`,
    /// or for no sort where there is none.
    pub(crate) fn tell_apart(&mut self, param: AnySort, sort: Option<Sort>) {
        self.told_apart.entry(param).or_default().insert(sort);
    }

    /// Whether `sort` is set apart, itself or by its family.
    fn is_set_apart(&self, sort: Sort) -> bool {
        let SortForm::Any(sort) = sort.0 else {
            return false;
        };
        let family = self.data_form(sort).map_or(sort, |(family, _)| *family);
        self.set_apart.contains(&family)
    }

    /// Each sort a value of `sort` is of one of: those a union is at, or itself.
    fn members(&self, sort: Sort) -> Vec<Sort> {
        if let SortForm::Any(any) = sort.0
            && let Some((family, parts)) = self.data_form(any)
            && self.unions.contains(family)
        {
            return parts.iter().flat_map(|part| self.members(*part)).collect();
        }
        vec![sort]
    }

    /// Whether some value may be one of both sorts. Two sorts of one form may share an empty
    /// collection, or a value that holds none of their parts'.
    fn may_share(&self, a: Sort, b: Sort) -> bool {
        let is_text = |seq| self.element_of(seq).0 == SortForm::Char;
        let shares = |a: Sort, b: Sort| match (a.0, b.0) {
            (SortForm::Fin(_), SortForm::Fin(_)) => a == b,
            (SortForm::Seq(one), SortForm::Seq(other)) => is_text(one) == is_text(other),
            _ => a == b || self.one_form(a, b),
        };
        let others = self.members(b);
        let mut each = self.members(a).into_iter();
        (self.is_set_apart(a) && self.is_set_apart(b))
            || each.any(|a| others.iter().any(|b| shares(a, *b)))
    }

    /// Whether the parameter `param` of a law over `params` may stand for `sort`, where each of
    /// them stands for the sort that `sorts` holds at its place, if it does yet.
    fn may_stand_for(
        &self,
        param: Sort,
        sort: Sort,
        params: &[AnySort],
        sorts: &[Option<Sort>],
    ) -> bool {
        let SortForm::Any(param) = param.0 else {
            return true;
        };
        let shares = |told: Sort| match told.param_in(params) {
            Some(at) => {
                let stands = sorts.get(at).copied().flatten();
                stands.is_some_and(|told| self.may_share(sort, told))
            }
            None => self.may_share(sort, told),
        };
        if self.kept_apart.contains(&param) && self.is_set_apart(sort) {
            return false;
        }
        let mut told = self.told_apart.get(&param).into_iter().flatten();
        !told.any(|told| told.is_none_or(shares))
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
        if let Some(at) = pattern.param_in(params) {
            if let Some(Some(bound)) = sorts.get(at) {
                return *bound == sort;
            }
            let stands = self.may_stand_for(pattern, sort, params, sorts);
            return match sorts.get_mut(at) {
                Some(open) if stands => {
                    *open = Some(sort);
                    true
                }
                Some(_) | None => false,
            };
        }
        if sort != pattern && self.one_form(pattern, sort) && self.mentions(pattern, params) {
            let (want, have) = (self.sort_parts(pattern), self.sort_parts(sort));
            return want.len() == have.len()
                && (want.into_iter().zip(have))
                    .all(|(want, have)| self.unify(want, have, params, sorts));
        }
        sort.fits(pattern)
    }

    /// `sort` with each of `params` put as the sort at its place in `sorts`.
    /// A sort of collections over a parameter becomes the one of its form
    /// over the sort put, which is the sort of every term a trigger matched
    /// there.
    fn resorted(&mut self, sort: Sort, params: &[AnySort], sorts: &[Sort]) -> Sort {
        if let Some(at) = sort.param_in(params) {
            return sorts.get(at).copied().unwrap_or(sort);
        }
        if self.mentions(sort, params) {
            let parts: Vec<Sort> = (self.sort_parts(sort).into_iter())
                .map(|part| self.resorted(part, params, sorts))
                .collect();
            return self.with_parts(sort, &parts);
        }
        sort
    }

    /// The head with each of `params` in the sorts it names put as the
    /// sort at its place in `sorts`.
    fn resorted_head(&mut self, head: Symbol, params: &[AnySort], sorts: &[Sort]) -> Symbol {
        let set = |store: &mut Store<K>, set: SetSort| {
            let member = store.resorted(store.member_of(set), params, sorts);
            store.set_sort(member)
        };
        match head {
            Symbol::Fn(f) => Symbol::Fn(self.resorted_fn(f, params, sorts)),
            Symbol::Set(op) => match op {
                SetOp::Listed(of) => Symbol::Set(SetOp::listed(set(self, of.0))),
                SetOp::Combined(_) | SetOp::Range(_) => head,
            },
            Symbol::Seq(SeqHead { sort, op }) => {
                let element = self.resorted(self.element_of(sort), params, sorts);
                let op = match op {
                    SeqOp::Members(of) => SeqOp::Members(set(self, of)),
                    SeqOp::Flatten(inner) => {
                        let inner_elem = self.resorted(self.element_of(inner), params, sorts);
                        SeqOp::Flatten(self.seq_sort(inner_elem))
                    }
                    SeqOp::Moves(Moving::Singly(outer)) => {
                        let each = self.resorted(self.element_of(outer), params, sorts);
                        SeqOp::Moves(Moving::Singly(self.seq_sort(each)))
                    }
                    SeqOp::Listed
                    | SeqOp::Moves(_)
                    | SeqOp::Length
                    | SeqOp::At
                    | SeqOp::Index
                    | SeqOp::LastIndex
                    | SeqOp::TrimEnd
                    | SeqOp::Contains => op,
                };
                Symbol::Seq(SeqHead {
                    sort: self.seq_sort(element),
                    op,
                })
            }
            Symbol::Map(MapHead { sort, op }) => {
                let (key, value) = self.entries_of(sort);
                let (key, value) = (
                    self.resorted(key, params, sorts),
                    self.resorted(value, params, sorts),
                );
                let op = match op {
                    MapOp::Keys(of) => MapOp::Keys(set(self, of)),
                    MapOp::Empty | MapOp::Get => op,
                };
                Symbol::Map(MapHead {
                    sort: self.map_sort(key, value),
                    op,
                })
            }
            Symbol::Make(MakeHead { sort, place }) => Symbol::Make(MakeHead {
                sort: self.resorted_data(sort, params, sorts),
                place,
            }),
            Symbol::Member | Symbol::Size | Symbol::Decimal(_) => head,
        }
    }

    /// The data sort `sort` with each of `params` put as the sort at its
    /// place in `sorts`: of a family, the family at its parts so put, and
    /// any other itself.
    fn resorted_data(&mut self, sort: AnySort, params: &[AnySort], sorts: &[Sort]) -> AnySort {
        let Some((family, parts)) = self.data_form(sort).cloned() else {
            return sort;
        };
        let parts: Box<[Sort]> = (parts.iter())
            .map(|part| self.resorted(*part, params, sorts))
            .collect();
        self.family_at(family, parts)
    }

    /// The function of `f`'s family at the sorts `f` takes and gives, with
    /// each of `params` put as the sort at its place in `sorts`.
    fn resorted_fn(&mut self, f: FnSym, params: &[AnySort], sorts: &[Sort]) -> FnSym {
        let Function {
            family,
            takes,
            result,
            ..
        } = self.function(f);
        let (family, takes, result) = (*family, takes.clone(), *result);
        if !(takes.iter().chain([&result])).any(|one| self.mentions(*one, params)) {
            return f;
        }
        let takes: Vec<Sort> = (takes.iter())
            .map(|one| self.resorted(*one, params, sorts))
            .collect();
        let result = self.resorted(result, params, sorts);
        self.function_at(family, &takes, result)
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
        let forms::Forall {
            params, vars, body, ..
        } = law;
        if vars.len() != values.len() || params.len() != sorts.len() {
            return Err(Error::WRONG_COUNT.into());
        }
        let (body, mut holds, mut vars) = (*body, *body, vars.to_vec());
        if !params.is_empty() {
            let done = HashMap::new();
            let mut how = Resort {
                params,
                sorts,
                done,
            };
            holds = self.rewrite(body, &mut how)?;
            for var in &mut vars {
                *var = self.rewrite(*var, &mut how)?;
            }
            // A set of every value of a sort is one at the new sort too.
            let read: Vec<SortUniverse> = (self.universes.values())
                .filter(|univ| how.done.contains_key(&univ.set))
                .copied()
                .collect();
            for univ in read {
                let univ = SortUniverse {
                    set: self.rewrite(univ.set, &mut how)?,
                    var: self.rewrite(univ.var, &mut how)?,
                    given: self.rewrite(univ.given, &mut how)?,
                    holds: self.rewrite(univ.holds, &mut how)?,
                };
                self.register_universe(univ);
            }
        }
        for (&var, &value) in vars.iter().zip(values) {
            if !self.sort(value).fits(self.sort(var)) {
                return Err(Error::WRONG_SORT.into());
            }
            holds = self.subst(holds, var, value)?;
        }
        Ok(holds)
    }
}

/// The place `n` of a sequence of `len` elements clamps to, as taking,
/// dropping and putting read it: 0 below 0, and the end past the end.
pub(crate) fn clamp(n: i128, len: usize) -> usize {
    usize::try_from(n.max(0)).map_or(len, |n| n.min(len))
}

/// The element of `xs` at the place `i`, where `i` is a place of it.
pub(crate) fn element<T: Clone>(xs: &[T], i: i128) -> Option<T> {
    usize::try_from(i).ok().and_then(|i| xs.get(i).cloned())
}

/// What a sequence operation gives of elements it reads.
pub(crate) enum Folded<T> {
    /// The elements of a sequence.
    Elements(Vec<T>),
    /// The element at a place.
    Element(T),
    /// A count of elements.
    Length(usize),
    /// The place of an element, and none where there is no such element.
    Place(Option<usize>),
    /// Whether something is so of the elements.
    Truth(bool),
    /// The members of a set of the sort.
    Members(SetSort, Vec<T>),
}

/// What a sequence operation reads beside its first sequence, each where it
/// reads one and it is known.
pub(crate) struct Beside<'a, T> {
    pub(crate) place: Option<i128>,
    pub(crate) second: Option<&'a [T]>,
    pub(crate) element: Option<&'a T>,
}

impl SeqOp {
    /// What it gives of the elements `xs`, where `same` tells of two elements
    /// whether they are one value: the one meaning of each operation the
    /// store folds and a model's evaluation computes. None where it reads an
    /// operand not given or a place `xs` has no element at, where it turns on
    /// two elements of which `same` tells nothing, or where the store does
    /// not fold it.
    pub(crate) fn folded<T: Clone>(
        self,
        xs: &[T],
        beside: &Beside<'_, T>,
        same: impl Fn(&T, &T) -> Option<bool>,
    ) -> Option<Folded<T>> {
        let &Beside {
            place,
            second,
            element: one,
        } = beside;
        let cut = |n: i128| clamp(n, xs.len());
        Some(match self {
            SeqOp::Length => Folded::Length(xs.len()),
            SeqOp::At => Folded::Element(element(xs, place?)?),
            SeqOp::Moves(Moving::Join) => {
                Folded::Elements(xs.iter().chain(second?).cloned().collect())
            }
            SeqOp::Moves(Moving::Take) => Folded::Elements(xs.get(..cut(place?))?.to_vec()),
            SeqOp::Moves(Moving::Drop) => Folded::Elements(xs.get(cut(place?)..)?.to_vec()),
            SeqOp::Members(set) => Folded::Members(set, xs.to_vec()),
            SeqOp::Index => Folded::Place(first_told(0..xs.len(), |at| same(&xs[at], one?))?),
            SeqOp::LastIndex => {
                Folded::Place(first_told((0..xs.len()).rev(), |at| same(&xs[at], one?))?)
            }
            SeqOp::TrimEnd => {
                let is_kept = |at: usize| same(&xs[at], one?).map(|is_it| !is_it);
                let last = first_told((0..xs.len()).rev(), is_kept)?;
                Folded::Elements(xs.get(..last.map_or(0, |last| last + 1))?.to_vec())
            }
            SeqOp::Contains => {
                let part = second?;
                let starts = 0..(xs.len() + 1).saturating_sub(part.len());
                let is_there = |from: usize| all_same(&xs[from..from + part.len()], part, &same);
                let mut open = false;
                for from in starts {
                    match is_there(from) {
                        Some(true) => return Some(Folded::Truth(true)),
                        Some(false) => {}
                        None => open = true,
                    }
                }
                if open {
                    return None;
                }
                Folded::Truth(false)
            }
            SeqOp::Listed
            | SeqOp::Moves(Moving::Replace | Moving::Insert | Moving::Singly(_))
            | SeqOp::Flatten(_) => return None,
        })
    }
}

/// The first of `places` that `is_so` holds at, and none where it holds at
/// none of them. None where it tells nothing of one before.
#[expect(clippy::option_option, reason = "not known, and known to be none")]
fn first_told(
    places: impl IntoIterator<Item = usize>,
    is_so: impl Fn(usize) -> Option<bool>,
) -> Option<Option<usize>> {
    for at in places {
        if is_so(at)? {
            return Some(Some(at));
        }
    }
    Some(None)
}

/// Whether the two rows of as many elements are one, where `same` tells it.
fn all_same<T>(xs: &[T], ys: &[T], same: impl Fn(&T, &T) -> Option<bool>) -> Option<bool> {
    let mut all = Some(true);
    for (x, y) in xs.iter().zip(ys) {
        match same(x, y) {
            Some(true) => {}
            Some(false) => return Some(false),
            None => all = None,
        }
    }
    all
}

/// What writing a model value out does at each form: a store read checks
/// that a term writes it, and a store written to builds that term.
trait ValueWriter<K> {
    type Out;
    fn store(&self) -> &Store<K>;
    fn named(&self, value: &Value, sort: Sort) -> Option<Self::Out>;
    fn truth(&mut self, holds: bool) -> Self::Out;
    fn number(&mut self, q: Rational) -> Self::Out;
    fn int(&mut self, n: i128) -> Self::Out;
    fn fin(&mut self, value: FinValue) -> Self::Out;
    fn char(&mut self, c: char) -> Self::Out;
    fn listed(&mut self, sort: SeqSort, each: Vec<Self::Out>) -> Self::Out;
    fn set(&mut self, sort: SetSort, each: Vec<Self::Out>) -> Self::Out;
    fn made(&mut self, sort: AnySort, variant: usize, each: Vec<Self::Out>) -> Option<Self::Out>;
}

/// The name of `value`, of `sort`, where it has one.
fn find(names: &Names, value: &Value, sort: Sort) -> Option<TermId> {
    // Only a value no term writes has a name, and most questions name none.
    (!names.is_empty()).then(|| names.get(&(sort, value.clone())).copied())?
}

/// A store read, to check that a term writes a value out.
struct WriteCheck<'a, K>(&'a Store<K>, &'a Names);

/// A store written to, to build the term that writes a value out.
struct WriteBuild<'a, K>(&'a mut Store<K>, &'a Names);

impl<K: Clone + Eq + Hash> ValueWriter<K> for WriteCheck<'_, K> {
    type Out = ();

    fn store(&self) -> &Store<K> {
        self.0
    }

    fn named(&self, value: &Value, sort: Sort) -> Option<()> {
        find(self.1, value, sort).map(|_| ())
    }

    fn truth(&mut self, _: bool) {}

    fn number(&mut self, _: Rational) {}

    fn int(&mut self, _: i128) {}

    fn fin(&mut self, _: FinValue) {}

    fn char(&mut self, _: char) {}

    fn listed(&mut self, _: SeqSort, _: Vec<()>) {}

    fn set(&mut self, _: SetSort, _: Vec<()>) {}

    fn made(&mut self, _: AnySort, _: usize, _: Vec<()>) -> Option<()> {
        Some(())
    }
}

impl<K: Clone + Eq + Hash> ValueWriter<K> for WriteBuild<'_, K> {
    type Out = TermId;

    fn store(&self) -> &Store<K> {
        self.0
    }

    fn named(&self, value: &Value, sort: Sort) -> Option<TermId> {
        find(self.1, value, sort)
    }

    fn truth(&mut self, holds: bool) -> TermId {
        self.0.konst(holds)
    }

    fn number(&mut self, q: Rational) -> TermId {
        self.0.num(Linear::constant(q))
    }

    fn int(&mut self, n: i128) -> TermId {
        self.0.int(n)
    }

    fn fin(&mut self, value: FinValue) -> TermId {
        self.0.value(value)
    }

    fn char(&mut self, c: char) -> TermId {
        self.0.char(c)
    }

    fn listed(&mut self, sort: SeqSort, each: Vec<TermId>) -> TermId {
        self.0.listed(sort, &each)
    }

    fn set(&mut self, sort: SetSort, each: Vec<TermId>) -> TermId {
        self.0.set_op(SetOp::listed(sort), &each)
    }

    fn made(&mut self, sort: AnySort, variant: usize, each: Vec<TermId>) -> Option<TermId> {
        self.0.make(sort, variant, &each).ok()
    }
}

/// `value`, of `sort`, written out by `to`, where a term writes it: a
/// truth, a number, a value of a finite sort, a char, a sequence or a set
/// of such, or a data value made of such. A value of an opaque sort or a
/// map is written by its name alone.
fn write<K: Clone + Eq + Hash, W: ValueWriter<K>>(
    to: &mut W,
    value: &Value,
    sort: Sort,
) -> Option<W::Out> {
    if let Some(name) = to.named(value, sort) {
        return Some(name);
    }
    Some(match (sort.0, value) {
        (SortForm::Bool, Value::Bool(holds)) => to.truth(*holds),
        (SortForm::Num(NumSort::Rat), Value::Num(q)) => to.number(*q),
        (SortForm::Num(NumSort::Int), Value::Num(q)) => to.int(q.as_int()?),
        (SortForm::Fin(fin), Value::Fin(at)) => to.fin(fin.value(*at)?),
        (SortForm::Char, Value::Char(c)) => to.char(*c),
        (SortForm::Seq(seq), Value::Seq(elements)) => {
            let of = to.store().element_of(seq);
            let each: Option<Vec<W::Out>> =
                (elements.iter()).map(|one| write(to, one, of)).collect();
            to.listed(seq, each?)
        }
        (SortForm::Set(set), Value::Set(members)) => {
            let of = to.store().member_of(set);
            let each: Option<Vec<W::Out>> = members.iter().map(|one| write(to, one, of)).collect();
            to.set(set, each?)
        }
        (SortForm::Any(any), Value::Data(made)) => {
            let fields = (to.store().data.get(&any)?)
                .fields_of(made.variant, made.fields.len())?
                .to_vec();
            let mut each = Vec::with_capacity(fields.len());
            for (f, one) in fields.iter().zip(&made.fields) {
                let of = to.store().function(*f).result;
                each.push(write(to, one, of)?);
            }
            to.made(any, made.variant, each)?
        }
        _ => return None,
    })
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
        if t == self.var {
            return Some(self.with);
        }
        let unread = |own: usize| !store.get(t).free.contains(&own);
        store.local_of(self.var).is_some_and(unread).then_some(t)
    }

    fn head(&mut self, _: &mut Store<K>, head: Symbol) -> Symbol {
        head
    }

    fn done(&mut self) -> &mut HashMap<TermId, TermId> {
        &mut self.done
    }
}

/// Each value a body reads from outside, no truth and no constant, as a
/// variable of its own by the order they are met in.
#[derive(Default)]
struct Outside {
    values: Vec<TermId>,
    done: HashMap<TermId, TermId>,
}

impl<K: Clone + Eq + Hash> Rewrite<K> for Outside {
    fn whole(&mut self, store: &mut Store<K>, t: TermId) -> Option<TermId> {
        let entry = store.get(t);
        let sort = store.sort(t);
        if !entry.free.is_empty() || matches!(entry.node, Node::Constant(_)) || sort == Sort::BOOL {
            return None;
        }
        let met = self.values.iter().position(|value| *value == t);
        let at = met.unwrap_or_else(|| {
            self.values.push(t);
            self.values.len() - 1
        });
        Some(store.local(sort, usize::MAX - at))
    }

    fn head(&mut self, _: &mut Store<K>, head: Symbol) -> Symbol {
        head
    }

    fn done(&mut self) -> &mut HashMap<TermId, TermId> {
        &mut self.done
    }
}

/// Each read of a value that is made as what it is made of.
struct ReadMade {
    done: HashMap<TermId, TermId>,
}

impl<K: Clone + Eq + Hash> Rewrite<K> for ReadMade {
    fn whole(&mut self, store: &mut Store<K>, t: TermId) -> Option<TermId> {
        let app = store.app(t)?;
        let (Symbol::Fn(f), &[of]) = (app.head, &*app.args) else {
            return None;
        };
        if !store.reads_data(f) {
            return None;
        }
        let of = store.rewrite(of, self).ok()?;
        store.read_of(f, of)
    }

    fn head(&mut self, _: &mut Store<K>, head: Symbol) -> Symbol {
        head
    }

    fn done(&mut self) -> &mut HashMap<TermId, TermId> {
        &mut self.done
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
        let at_sort = match store.get(t).node {
            Node::Local(forms::Local(sort, own)) => {
                let sort = store.resorted(sort, self.params, self.sorts);
                Node::Local(forms::Local(sort, own))
            }
            // A variable whose sort reads a parameter is one at each sort.
            Node::Own(forms::Own(Owned::Var(sort, at))) => {
                let sort = store.resorted(sort, self.params, self.sorts);
                Node::Own(forms::Own(Owned::Var(sort, at)))
            }
            _ => return None,
        };
        let whole = store.intern(at_sort);
        self.done.insert(t, whole);
        Some(whole)
    }

    fn head(&mut self, store: &mut Store<K>, head: Symbol) -> Symbol {
        store.resorted_head(head, self.params, self.sorts)
    }

    fn done(&mut self) -> &mut HashMap<TermId, TermId> {
        &mut self.done
    }
}
