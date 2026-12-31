//! A term for the value a model gives a variable. Each part of it is a term of
//! the inputs with which what is asked of the variable still holds in the
//! model: what is asked sets some beside the part, some of a member of a
//! collection, and the value is written out where none does. So at other inputs
//! the term is what is asked there, as far as one model can say.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use fair_lang_base::Rational;

use crate::answer::{Checked, Defect, Unanswered};
use crate::engine::Engine;
use crate::linear::{Linear, LinearBound};
use crate::model::{Eval, Model};
use crate::store::handle::Term;
use crate::store::head::{SeqOp, SetOp};
use crate::store::node::Node;
use crate::store::sort::held::{AnySort, MapSort, Sort};
use crate::store::sort::{BoolS, SortForm, Sx, TermId};
use crate::store::term::Store;
use crate::store::value::{DataValue, Value};

mod calls;

/// The most terms of one kind that are tried for one part.
const TRIED: usize = 24;

/// How deep in a member a part of the value is looked for.
const DEEP: usize = 3;

/// The first number of a variable bound round what is asked, whose own binders
/// count from one.
const BOUND: usize = 1 << 16;

/// A term and what is so of each name of its own that it reads.
pub type Termed<'s> = (Term<'s>, Vec<Sx<'s, BoolS>>);

/// Whether a key is an input's, and what gives a new key for each name.
pub type Keys<'a, K> = (&'a dyn Fn(&K) -> bool, &'a mut dyn FnMut() -> K);

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// A term with which `asked`, which reads the variable `of`, holds in `model` as it
    /// does of the value `of` has there: one that reads variables whose key `inputs`
    /// holds of alone, and names of the keys `name` gives, but where `rest` keeps what
    /// `of` has. None where no term gives that, or `rest` keeps all of it. What a call of
    /// the variable gives is as `said` has it, which is so in `model` whatever `of` is.
    ///
    /// # Errors
    /// A number is out of range, or the solver's own fault.
    pub fn term_for(
        &mut self,
        model: &Model<'s>,
        (of, asked, said): (Term<'s>, Sx<'s, BoolS>, &[Sx<'s, BoolS>]),
        rest: Rest<'_, 's>,
        (inputs, name): Keys<'_, K>,
    ) -> Result<Option<Termed<'s>>, Unanswered> {
        let said: Vec<TermId> = said.iter().map(|said| said.id()).collect();
        let there = calls::put_as_said(self.store, model, (of.id(), asked.id()), &said)?;
        let mut wanted = Wanted::of(self.store, (of.id(), asked.id(), there), inputs)?;
        let (leans, had): (&[Lean], &[Term<'s>]) = match rest {
            Rest::Kept => (&[Lean::Kept], &[]),
            Rest::Written(had, least) => {
                wanted.least = least.map(|(term, reads)| (term.id(), reads));
                (&[Lean::Inputs, Lean::Members, Lean::Written], had)
            }
        };
        let had: Vec<TermId> = had.iter().map(|term| term.id()).collect();
        for &lean in leans {
            let mut making = Making::new(self.store, (model, &wanted), &mut *name);
            making.lean = lean;
            if let Some(term) = making.whole()?.filter(|term| !had.contains(term)) {
                return Ok(Some(making.termed(term)));
            }
        }
        Ok(None)
    }

    /// Each term that reads variables whose key `inputs` holds of alone that `asked`
    /// sets beside the variable `of`, of its sort.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn terms_beside(
        &mut self,
        (of, asked): (Term<'s>, Sx<'s, BoolS>),
        inputs: &dyn Fn(&K) -> bool,
    ) -> Result<Vec<Term<'s>>, Unanswered> {
        let Beside(stated) = Beside::of(self.store, (of.id(), asked.id()), inputs)?;
        let sort = self.store.sort(of.id());
        let mut found: Vec<TermId> = Vec::new();
        for one in stated {
            let is_whole = one.part == of.id() && self.store.sort(one.term) == sort;
            if is_whole && one.under.is_empty() && !found.contains(&one.term) {
                found.push(one.term);
            }
        }
        Ok(found.into_iter().map(|id| Term::of(id, sort)).collect())
    }
}

/// What a part of a value is that what is asked sets no term beside.
#[derive(Clone, Copy)]
pub enum Rest<'a, 's> {
    /// What the variable has there.
    Kept,
    /// A term with the value it has in the model. A text that nothing says anything of is
    /// that of the least value given, which is of its type whether or not what is asked
    /// reads its letters. The whole is none of the terms given.
    Written(&'a [Term<'s>], Option<(Term<'s>, ReadsLetters)>),
}

/// Whether what is asked reads the letters of the texts whose types ask something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReadsLetters(pub bool);

/// What is asked of a variable.
struct Wanted {
    of: TermId,
    asked: TermId,
    /// The same as far as the model says, with each call put as what it gives there. At
    /// other inputs it may ask something else.
    there: TermId,
    beside: Beside,
    /// The terms that what is asked reads of the inputs alone.
    free: Vec<TermId>,
    /// The least value of its type.
    least: Option<(TermId, ReadsLetters)>,
}

impl Wanted {
    fn of<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        (of, asked, there): (TermId, TermId, TermId),
        inputs: &dyn Fn(&K) -> bool,
    ) -> Result<Wanted, Unanswered> {
        let mut beside = Beside::of(store, (of, asked), inputs)?;
        if there != asked {
            beside.0.extend(Beside::of(store, (of, there), inputs)?.0);
        }
        let (reads, _) = store.of_inputs(&[asked], inputs);
        let mut free: Vec<TermId> = (reads.into_iter())
            .filter(|(t, reads)| *reads && !store.is_constant(*t))
            .map(|(t, _)| t)
            .collect();
        free.sort_unstable();
        Ok(Wanted {
            of,
            asked,
            there,
            beside,
            free,
            least: None,
        })
    }
}

/// What a part of the value is written as first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lean {
    /// A term of the inputs.
    Inputs,
    /// What is read of a member of a collection.
    Members,
    /// The value itself.
    Written,
    /// What is asked to be beside it, and else what the variable has there.
    Kept,
}

/// One kind of term that is tried for a part of the value.
#[derive(Clone, Copy)]
enum Kind {
    /// What is asked sets it beside the part.
    Stated,
    /// What is asked sets it beside the part, of a member of a collection.
    OfMember,
    /// The part is one of the collection's members, as what is asked says.
    Member,
    /// It has the part's value.
    Alike,
    /// It is read of a member, and has the part's value.
    InMember,
    /// It is of the part's sort.
    Other,
    /// It is the text the least value has there.
    Least,
}

impl Lean {
    fn kinds(self) -> &'static [Kind] {
        match self {
            Lean::Inputs => &[
                Kind::Stated,
                Kind::OfMember,
                Kind::Member,
                Kind::Alike,
                Kind::InMember,
                Kind::Other,
                Kind::Least,
            ],
            Lean::Members => &[Kind::OfMember, Kind::InMember, Kind::Stated],
            Lean::Written => &[],
            Lean::Kept => &[Kind::Stated, Kind::OfMember, Kind::Member],
        }
    }
}

/// What a term reads.
#[derive(Clone, Copy, Default)]
struct Reads {
    /// The variable.
    of: bool,
    /// A name that is no input.
    other: bool,
}

/// The binders a term stands under: each one's variable, and the set it is of.
type Under = Rc<[(TermId, TermId)]>;

/// A term what is asked sets beside a part of the variable: one that is the same,
/// a bound of it, or an argument beside it.
struct Stated {
    part: TermId,
    term: TermId,
    /// The binders of the bound variables it reads.
    under: Vec<(TermId, TermId)>,
}

/// The terms what is asked sets beside each part of the variable.
struct Beside(Vec<Stated>);

impl Beside {
    fn of<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        (of, asked): (TermId, TermId),
        inputs: &dyn Fn(&K) -> bool,
    ) -> Result<Beside, Unanswered> {
        let reads = reads_of(store, asked, of, inputs);
        let is_of = |t: &TermId| reads.get(t).is_some_and(|reads| reads.of);
        let is_input = |t: &TermId| reads.get(t).is_some_and(|reads| !reads.of && !reads.other);
        let mut found = Vec::new();
        let mut seen: HashSet<(TermId, Under)> = HashSet::new();
        let mut todo: Vec<(TermId, Under)> = vec![(asked, Rc::from([]))];
        while let Some((t, under)) = todo.pop() {
            if !is_of(&t) || !seen.insert((t, under.clone())) {
                continue;
            }
            let node = store.get(t).node.clone();
            if let Node::Every(every) = &node {
                let own = number(store, every.var());
                let mut inner: Vec<_> = (under.iter().copied())
                    .filter(|(var, _)| number(store, *var) != own)
                    .collect();
                if is_input(&every.set()) {
                    inner.push((every.var(), every.set()));
                }
                todo.push((every.body(), Rc::from(inner)));
                todo.push((every.set(), under));
                continue;
            }
            let mut pairs = Vec::new();
            if let Node::AtMost(at_most) = &node {
                for bound in [&at_most.sides().holds, &at_most.sides().fails] {
                    if let Some((part, sum)) = bounded(bound, &is_of)?
                        && sum.terms().all(|(v, _)| is_input(&v.id))
                    {
                        pairs.push((part, store.num(sum)));
                    }
                }
            }
            let parts = Store::<K>::parts(&node);
            if matches!(node, Node::Same(_) | Node::App(_)) {
                for part in parts.iter().filter(|part| is_of(part)) {
                    let others = parts.iter().filter(|other| is_input(other));
                    pairs.extend(others.map(|other| (*part, *other)));
                }
            }
            for (part, term) in pairs {
                if store.get(part).free.is_empty()
                    && let Some(under) = binders(store, term, &under)
                {
                    found.push(Stated { part, term, under });
                }
            }
            todo.extend(parts.into_iter().rev().map(|part| (part, under.clone())));
        }
        Ok(Beside(found))
    }
}

/// What each term `root` is built of reads.
fn reads_of<K: Clone + Eq + Hash>(
    store: &Store<K>,
    root: TermId,
    of: TermId,
    inputs: &dyn Fn(&K) -> bool,
) -> HashMap<TermId, Reads> {
    let own: HashSet<TermId> = store.vars(&[root], inputs).into_iter().collect();
    let mut reads: HashMap<TermId, Reads> = HashMap::new();
    let mut todo = vec![(root, false)];
    while let Some((t, parts_read)) = todo.pop() {
        if reads.contains_key(&t) {
            continue;
        }
        let node = &store.get(t).node;
        let mut parts = Store::<K>::parts(node);
        parts.extend(store.hidden_pred(node).map(|(_, pred)| pred));
        if !parts_read && !parts.is_empty() {
            todo.push((t, true));
            todo.extend(parts.into_iter().map(|part| (part, false)));
            continue;
        }
        let mut read = Reads {
            of: t == of,
            other: matches!(node, Node::Own(_)) && t != of && !own.contains(&t),
        };
        for part in parts.iter().filter_map(|part| reads.get(part)) {
            read.of |= part.of;
            read.other |= part.other;
        }
        reads.insert(t, read);
    }
    reads
}

/// The number of a bound variable.
pub(crate) fn number<K: Clone + Eq + Hash>(store: &Store<K>, var: TermId) -> Option<usize> {
    store.get(var).free.first().copied()
}

/// The binders among `under` of the bound variables `term` reads, and of those
/// their sets read: none where one of them has none.
fn binders<K: Clone + Eq + Hash>(
    store: &Store<K>,
    term: TermId,
    under: &Under,
) -> Option<Vec<(TermId, TermId)>> {
    let mut open: HashSet<usize> = store.get(term).free.iter().copied().collect();
    let mut found = Vec::new();
    for (var, set) in under.iter().rev() {
        if number(store, *var).is_some_and(|own| open.remove(&own)) {
            open.extend(store.get(*set).free.iter().copied());
            found.push((*var, *set));
        }
    }
    found.reverse();
    open.is_empty().then_some(found)
}

/// The one number of `bound` that `is_of` holds of, with the sum of the others
/// that it is at most or at least.
pub(crate) fn bounded(
    bound: &LinearBound,
    is_of: &dyn Fn(&TermId) -> bool,
) -> Checked<Option<(TermId, Linear)>> {
    let mut open = bound.form().terms().filter(|(v, _)| is_of(&v.id));
    let (Some((v, by)), None) = (open.next(), open.next()) else {
        return Ok(None);
    };
    let (one, less) = (Rational::from(1), Rational::from(-1));
    let rest = Linear::of(bound.form().without(v));
    let limit = Linear::constant(bound.limit());
    Ok(if by == one {
        Some((v.id, limit.plus(&rest, less)?))
    } else if by == less {
        Some((v.id, rest.plus(&limit, less)?))
    } else {
        None
    })
}

/// One part of the value: what stands for it, or the parts it is made of.
struct Part {
    of: TermId,
    sort: Sort,
    value: Value,
    term: Option<TermId>,
    made: Option<(AnySort, usize, Vec<Part>)>,
}

impl Part {
    fn at(&mut self, path: &[usize]) -> Option<&mut Part> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        self.made.as_mut()?.2.get_mut(*first)?.at(rest)
    }

    /// Whether a term stands for it or for a part of it.
    fn is_set(&self) -> bool {
        let mut parts = self.made.iter().flat_map(|(.., parts)| parts);
        self.term.is_some() || parts.any(Part::is_set)
    }

    fn value(&self) -> Value {
        match &self.made {
            Some((_, variant, parts)) if self.term.is_none() => Value::Data(DataValue {
                variant: *variant,
                fields: parts.iter().map(Part::value).collect(),
            }),
            _ => self.value.clone(),
        }
    }
}

/// One member of a collection that the term reads.
struct Pick {
    set: TermId,
    /// The member the model is read with.
    member: Value,
    name: TermId,
    of: Sort,
}

/// The term as it is made.
struct Making<'a, 's, K> {
    store: &'a mut Store<K>,
    /// The model, with each member picked as the value of its name.
    model: Model<'s>,
    wanted: &'a Wanted,
    name: &'a mut dyn FnMut() -> K,
    lean: Lean,
    picks: Vec<Pick>,
    /// What each name of its own stands for.
    facts: Vec<TermId>,
}

impl<'a, 's, K: Clone + Eq + Hash> Making<'a, 's, K> {
    fn new(
        store: &'a mut Store<K>,
        (model, wanted): (&Model<'s>, &'a Wanted),
        name: &'a mut dyn FnMut() -> K,
    ) -> Making<'a, 's, K> {
        Making {
            store,
            model: model.clone(),
            wanted,
            name,
            lean: Lean::Inputs,
            picks: Vec::new(),
            facts: Vec::new(),
        }
    }

    /// `term`, with what was said of its names.
    fn termed(self, term: TermId) -> Termed<'s> {
        let facts = self.facts.into_iter().map(Sx::new).collect();
        (Term::of(term, self.store.sort(term)), facts)
    }
}

impl<K: Clone + Eq + Hash> Making<'_, '_, K> {
    /// The term of the whole variable, where one is made.
    fn whole(&mut self) -> Result<Option<TermId>, Unanswered> {
        let mut whole = self.part(self.wanted.of)?;
        self.settle(&mut whole, &mut Vec::new())?;
        if self.lean == Lean::Kept && !whole.is_set() {
            return Ok(None);
        }
        match self.term(&whole)? {
            Some(term) if self.picks_hold(term)? => Ok(Some(term)),
            _ => Ok(None),
        }
    }

    /// The part of the variable that `of` reads, as the model gives it.
    fn part(&mut self, of: TermId) -> Result<Part, Unanswered> {
        let (sort, value) = (self.store.sort(of), self.model.whole_value(self.store, of)?);
        let mut made = None;
        if let (SortForm::Any(any), Value::Data(data)) = (sort.0, &value) {
            let reads = self.store.data(sort);
            let reads = reads.and_then(|reads| reads.fields_of(data.variant, data.fields.len()));
            let mut parts = Vec::with_capacity(data.fields.len());
            for read in reads.ok_or(Defect::UNREAD)?.to_vec() {
                let field = self.store.apply(read, &[of]);
                parts.push(self.part(field.map_err(|_| Defect::UNREAD)?)?);
            }
            made = Some((any, data.variant, parts));
        }
        Ok(Part {
            of,
            sort,
            value,
            term: None,
            made,
        })
    }

    /// Puts a term for the part of `whole` at `path`, or for the parts of it.
    fn settle(&mut self, whole: &mut Part, path: &mut Vec<usize>) -> Result<(), Unanswered> {
        let Some(part) = whole.at(path) else {
            return Ok(());
        };
        let (of, sort, had) = (part.of, part.sort, part.value.clone());
        for kind in self.lean.kinds() {
            for term in self.tried(*kind, (of, sort), &had)? {
                let value = self.model.whole_value(self.store, term)?;
                // Where the letters are not read, only the type says that it fits.
                let is_same = value == had
                    || matches!(
                        (kind, self.wanted.least),
                        (Kind::Least, Some((_, ReadsLetters(false))))
                    );
                if let Some(part) = whole.at(path) {
                    (part.value, part.term) = (value, Some(term));
                }
                if is_same || self.holds_with(whole.value()) {
                    return Ok(());
                }
            }
        }
        let count = match whole.at(path) {
            Some(part) => {
                (part.value, part.term) = (had, None);
                part.made.as_ref().map_or(0, |(_, _, parts)| parts.len())
            }
            None => 0,
        };
        for nth in 0..count {
            path.push(nth);
            self.settle(whole, path)?;
            path.pop();
        }
        Ok(())
    }

    /// The terms of `kind` tried for the part `of`, of `sort`, which has the value
    /// `had`.
    fn tried(
        &mut self,
        kind: Kind,
        (of, sort): (TermId, Sort),
        had: &Value,
    ) -> Result<Vec<TermId>, Unanswered> {
        // Either truth is soon written out.
        if sort == Sort::BOOL && !matches!(kind, Kind::Stated) {
            return Ok(Vec::new());
        }
        let beside = (self.wanted.beside.0.iter()).filter(|one| one.part == of);
        let mut tried = Vec::new();
        match kind {
            Kind::Stated => {
                let ground = beside.filter(|one| one.under.is_empty());
                let ground = ground.filter(|one| self.store.sort(one.term) == sort);
                tried.extend(ground.map(|one| one.term));
            }
            Kind::OfMember => {
                let drawn: Vec<_> = beside
                    .filter(|one| !one.under.is_empty() && self.store.sort(one.term) == sort)
                    .map(|one| (one.term, one.under.clone()))
                    .collect();
                for (term, under) in drawn {
                    tried.extend(self.drawn(term, &under, had, &mut { TRIED })?);
                }
            }
            Kind::Member => {
                let near: Vec<TermId> = beside
                    .filter(|one| one.under.is_empty())
                    .map(|one| one.term)
                    .collect();
                for of in near {
                    tried.extend(self.in_member(of, (sort, had), 0)?);
                }
            }
            Kind::InMember => {
                for of in self.wanted.free.clone() {
                    tried.extend(self.in_member(of, (sort, had), DEEP)?);
                    if !tried.is_empty() {
                        break;
                    }
                }
            }
            Kind::Least => {
                let is_text = matches!(sort.0, SortForm::Seq(seq)
                    if self.store.element_of(seq) == Sort::CHAR);
                if let (true, Some((least, _))) = (is_text, self.wanted.least) {
                    let there = self.store.subst(of, self.wanted.of, least)?;
                    let value = self.model.whole_value(self.store, there)?;
                    tried.extend(self.store.value_term(&value, sort));
                }
            }
            Kind::Alike | Kind::Other => {
                for t in self.wanted.free.iter().copied() {
                    if self.store.sort(t) == sort {
                        let is_same = self.model.whole_value(self.store, t)? == *had;
                        if is_same == matches!(kind, Kind::Alike) {
                            tried.push(t);
                        }
                    }
                }
            }
        }
        let mut seen = HashSet::new();
        tried.retain(|t| seen.insert(*t));
        tried.truncate(TRIED);
        Ok(tried)
    }

    /// `term` with a member of its set for each variable of `under`, where it has the
    /// value `had` of some.
    fn drawn(
        &mut self,
        term: TermId,
        under: &[(TermId, TermId)],
        had: &Value,
        left: &mut usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let Some((&(var, set), rest)) = under.split_first() else {
            let is_same = self.model.whole_value(self.store, term)? == *had;
            return Ok(is_same.then_some(term));
        };
        for member in self.members(set)? {
            if *left == 0 {
                break;
            }
            *left -= 1;
            let name = self.picked(set, member);
            let term = self.store.subst(term, var, name)?;
            let mut inner = Vec::with_capacity(rest.len());
            for (of, set) in rest {
                inner.push((*of, self.store.subst(*set, var, name)?));
            }
            if let Some(found) = self.drawn(term, &inner, had, left)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The members of `set` in the model.
    fn members(&self, set: TermId) -> Result<Vec<Value>, Unanswered> {
        let value = Eval::new(self.store, &self.model).value(set)?;
        let members = value.as_set().ok_or(Defect::UNREAD)?;
        Ok(members.iter().take(TRIED).cloned().collect())
    }

    /// The name of the `member` of `set`.
    fn picked(&mut self, set: TermId, member: Value) -> TermId {
        let known = (self.picks.iter()).find(|one| one.set == set && one.member == member);
        if let Some(known) = known {
            return known.name;
        }
        let of = match self.store.sort(set).0 {
            SortForm::Set(set) => self.store.member_of(set),
            _ => self.store.sort(set),
        };
        let name = self.named(of);
        self.model.put(name, member.clone());
        self.picks.push(Pick {
            set,
            member,
            name,
            of,
        });
        name
    }

    /// What has the value `had` of a member of the collection `of`, or of what a map
    /// holds under one, at most `deep` fields down.
    fn in_member(
        &mut self,
        of: TermId,
        had: (Sort, &Value),
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let mut map: Option<MapSort> = None;
        let set = match self.store.sort(of).0 {
            SortForm::Set(_) => of,
            SortForm::Seq(seq) => {
                let set = self.store.set_sort(self.store.element_of(seq));
                let members = self.store.seq_op(SeqOp::Members(set), &[of]);
                members.map_err(|_| Defect::UNREAD)?
            }
            SortForm::Map(sort) => {
                map = Some(sort);
                self.store.keys(sort, of)
            }
            _ => return Ok(None),
        };
        for member in self.members(set)? {
            let name = self.picked(set, member);
            let mut found = self.read_in(name, had, deep)?;
            if let (None, Some(sort)) = (found, map) {
                let under = self.store.get_at(sort, of, name);
                found = self.read_in(under.map_err(|_| Defect::UNREAD)?, had, deep)?;
            }
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// The part of `term` that is of the sort and has the value `had` gives.
    fn read_in(
        &mut self,
        term: TermId,
        (sort, had): (Sort, &Value),
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let own = self.store.sort(term);
        let value = self.model.whole_value(self.store, term)?;
        if own == sort && value == *had {
            return Ok(Some(term));
        }
        let (Value::Data(data), true) = (&value, deep > 0) else {
            return Ok(None);
        };
        let reads = self.store.data(own);
        let reads = reads.and_then(|reads| reads.fields_of(data.variant, data.fields.len()));
        for read in reads.unwrap_or_default().to_vec() {
            let field = self.store.apply(read, &[term]);
            let field = field.map_err(|_| Defect::UNREAD)?;
            if let Some(found) = self.read_in(field, (sort, had), deep - 1)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Says of the members `term` reads that they are ones with which what is asked
    /// holds of it, where any are. False where it cannot be said: what is counted
    /// reads no variable bound round the count, and what a name of its own stands for
    /// is not another for each member.
    fn picks_hold(&mut self, term: TermId) -> Result<bool, Unanswered> {
        let mut read: HashSet<TermId> = (self.store.vars(&[term], &|_| true).into_iter()).collect();
        let mut picks = Vec::new();
        for pick in self.picks.iter().rev() {
            if read.contains(&pick.name) {
                read.extend(self.store.vars(&[pick.set], &|_| true));
                picks.push((pick.name, pick.set, pick.of));
            }
        }
        if picks.is_empty() {
            return Ok(true);
        }
        let holds = self.store.subst(self.wanted.asked, self.wanted.of, term)?;
        let names: Vec<TermId> = picks.iter().map(|(name, ..)| *name).collect();
        let read_by_facts = self.store.vars(&self.facts, &|_| true);
        let is_held = read_by_facts.iter().any(|var| names.contains(var));
        if is_held || self.store.counts_by(holds, &names) {
            return Ok(false);
        }
        let mut none = self.store.not(holds);
        let mut all = vec![holds];
        for (nth, (name, set, of)) in picks.into_iter().enumerate() {
            let var = self.store.local(of, BOUND + nth);
            none = self.store.subst(none, name, var)?;
            none = self.store.every(set, var, none);
            all.push(self.store.in_set(name, set));
        }
        let all = self.store.and(all);
        let fact = self.store.or([none, all]);
        self.facts.push(fact);
        Ok(true)
    }

    /// Whether what is asked holds in the model where the variable has `value`.
    fn holds_with(&self, value: Value) -> bool {
        let mut model = self.model.clone();
        model.put(self.wanted.of, value);
        Eval::new(self.store, &model).of::<BoolS>(self.wanted.there) == Ok(true)
    }

    /// The term of `part`.
    fn term(&mut self, part: &Part) -> Result<Option<TermId>, Unanswered> {
        if part.term.is_some() {
            return Ok(part.term);
        }
        let Some((any, variant, parts)) = &part.made else {
            if self.lean == Lean::Kept {
                return Ok(Some(part.of));
            }
            return self.written(&part.value, part.sort, Some(part.of));
        };
        let mut fields = Vec::with_capacity(parts.len());
        for part in parts {
            let Some(field) = self.term(part)? else {
                return Ok(None);
            };
            fields.push(field);
        }
        let made = self.store.make(*any, *variant, &fields);
        Ok(Some(made.map_err(|_| Defect::UNREAD)?))
    }

    /// The value of the part `of` written out, with a term of the inputs or a name of
    /// its own for each value in it that no term writes. What a collection holds is
    /// a term of the inputs where one has its value.
    fn written(
        &mut self,
        value: &Value,
        sort: Sort,
        of: Option<TermId>,
    ) -> Result<Option<TermId>, Unanswered> {
        if (self.lean == Lean::Written || !self.holds_items(value, sort))
            && let Some(written) = self.store.value_term(value, sort)
        {
            return Ok(Some(written));
        }
        Ok(match (sort.0, value) {
            (SortForm::Any(any), Value::Data(data)) => {
                let reads = self.store.data(sort);
                let reads = reads.and_then(|of| of.variants().get(data.variant));
                let sorts: Vec<Sort> = (reads.into_iter().flatten())
                    .map(|read| self.store.function(*read).result)
                    .collect();
                let mut fields = Vec::with_capacity(sorts.len());
                for (one, sort) in data.fields.iter().zip(sorts) {
                    let Some(one) = self.written(one, sort, None)? else {
                        return Ok(None);
                    };
                    fields.push(one);
                }
                let made = self.store.make(any, data.variant, &fields);
                Some(made.map_err(|_| Defect::UNREAD)?)
            }
            (SortForm::Any(_), _) => {
                let mut of_it = None;
                for term in self.wanted.free.clone() {
                    if self.store.sort(term) == sort {
                        if self.model.whole_value(self.store, term)? == *value {
                            return Ok(Some(term));
                        }
                        of_it = of_it.or(Some(term));
                    }
                }
                Some(of_it.unwrap_or_else(|| self.named(sort)))
            }
            (SortForm::Seq(seq), Value::Seq(items)) => {
                let items = self.each(items.iter(), self.store.element_of(seq), of)?;
                items.map(|items| self.store.listed(seq, &items))
            }
            (SortForm::Set(set), Value::Set(items)) => {
                let items = self.each(items.iter(), self.store.member_of(set), of)?;
                items.map(|items| self.store.set_op(SetOp::listed(set), &items))
            }
            (SortForm::Map(map), Value::Map(held)) if held.is_empty() => {
                Some(self.store.empty_map(map))
            }
            (SortForm::Map(map), Value::Map(held)) => {
                let (key, under) = self.store.entries_of(map);
                let keys = self.each(held.keys(), key, of)?;
                let (Some(keys), Some(values)) = (keys, self.each(held.values(), under, of)?)
                else {
                    return Ok(None);
                };
                let name = self.named(sort);
                let set = self.store.set_sort(key);
                let all = self.store.set_op(SetOp::listed(set), &keys);
                let own = self.store.keys(map, name);
                let is_keyed = self.store.same(own, all)?;
                self.facts.push(is_keyed);
                for (nth, value) in values.into_iter().enumerate() {
                    let at = self.store.get_at(map, name, keys[nth]);
                    let holds = self.store.same(at.map_err(|_| Defect::UNREAD)?, value)?;
                    // Two keys may be one at other inputs, where the first entry stands.
                    let mut ways = vec![holds];
                    for earlier in &keys[..nth] {
                        ways.push(self.store.same(*earlier, keys[nth])?);
                    }
                    let fact = self.store.or(ways);
                    self.facts.push(fact);
                }
                Some(name)
            }
            _ => None,
        })
    }

    /// Whether the value is a collection that holds something, of other than chars.
    fn holds_items(&self, value: &Value, sort: Sort) -> bool {
        match (sort.0, value) {
            (SortForm::Seq(seq), Value::Seq(items)) => {
                !items.is_empty() && self.store.element_of(seq) != Sort::CHAR
            }
            (SortForm::Set(_), Value::Set(items)) => !items.is_empty(),
            (SortForm::Map(_), Value::Map(held)) => !held.is_empty(),
            _ => false,
        }
    }

    /// A term for each of `values`, of `sort`, which the part `of` holds.
    fn each<'v>(
        &mut self,
        values: impl Iterator<Item = &'v Value>,
        sort: Sort,
        of: Option<TermId>,
    ) -> Result<Option<Vec<TermId>>, Unanswered> {
        let mut each = Vec::new();
        for value in values {
            let one = match self.item(of, value, sort)? {
                None => self.written(value, sort, None)?,
                one => one,
            };
            let Some(one) = one else {
                return Ok(None);
            };
            each.push(one);
        }
        Ok(Some(each))
    }

    /// A term of the inputs that has the value `had`, of `sort`, which the part `of`
    /// holds.
    fn item(
        &mut self,
        of: Option<TermId>,
        had: &Value,
        sort: Sort,
    ) -> Result<Option<TermId>, Unanswered> {
        let kinds: &[Kind] = match (self.lean, of) {
            (Lean::Written, _) => &[],
            (_, None) => &[Kind::Alike],
            (_, Some(_)) => &[Kind::Stated, Kind::OfMember, Kind::Alike],
        };
        for kind in kinds {
            for term in self.tried(*kind, (of.unwrap_or(self.wanted.of), sort), had)? {
                if self.model.whole_value(self.store, term)? == *had {
                    return Ok(Some(term));
                }
            }
        }
        Ok(None)
    }

    fn named(&mut self, sort: Sort) -> TermId {
        let key = (self.name)();
        self.store.var(sort, key)
    }
}
