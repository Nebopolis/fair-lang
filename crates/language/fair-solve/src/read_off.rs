//! A value read off what is asked of it, as a term of the inputs: each part is the
//! first term stated beside it with which what is asked of that part alone holds.
//! What is asked of a map or a set speaks of one key at a time, so under each key
//! it holds what is stated there, over the keys that the inputs reach. Nothing
//! says that all that is asked holds of the term: whoever asks shows it.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::answer::{Defect, Unanswered};
use crate::engine::Engine;
use crate::linear::Linear;
use crate::store::head::{Combine, SeqOp, SetOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::held::{AnySort, FinValue, FnSym, MapSort, SetSort, Sort};
use crate::store::sort::{BoolS, SortForm, Sorted, Sx, TermId};
use crate::store::term::Store;
use crate::store::value::Value;
use crate::termed::{bounded, number};
use crate::store::handle::Term;

/// The most terms stated beside one part that are read.
const STATED: usize = 4;

/// The most variants of one part that are read.
const VARIANTS: usize = 6;

/// How deep in a part the parts of its variants are read.
const DEEP: usize = 3;

/// The most collections and keys of the inputs that a map or a set ranges over.
const REACH: usize = 24;

/// The first number of a variable bound here, past those of what is asked.
const BOUND: usize = 1 << 20;

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// What picks a value of the variable `of` at any inputs `takes`, read off `asked`:
    /// some value of it meets all of them, whatever the inputs are. A part of which
    /// nothing is asked is that of `least`. None where nothing is read off.
    ///
    /// # Errors
    /// A number is out of range, or the solver's own fault.
    pub fn read_off(
        &mut self,
        (of, asked): (Term<'s>, Sx<'s, BoolS>),
        least: Option<Term<'s>>,
        (takes, name): (&[Term<'s>], &mut dyn FnMut() -> K),
    ) -> Result<Option<ReadAs<'s>>, Unanswered> {
        let inputs = takes.iter().map(|takes| takes.id()).collect();
        let mut reading = ReadOff {
            store: self.store,
            name,
            inputs,
            open: Vec::new(),
            context: Vec::new(),
            facts: Vec::new(),
            bound: BOUND,
        };
        let (of, least) = (of.id(), least.map(|least| least.id()));
        let picks = reading.picked(asked.id(), Part { of, least })?;
        if std::env::var_os("FAIR_DUMP").is_some() {
            eprintln!("ASKED of v{}: {}\n", of.index(), crate::dbg::told(self.store, asked.id()));
            for fact in picks.iter().flatten() { eprintln!("  PICK {}\n", crate::dbg::told(self.store, *fact)); }
        }
        let Some(picks) = picks else {
            return Ok(None);
        };
        let mut left = Vec::new();
        for one in self.store.conjuncts(asked.id()) {
            let each = self.store.each_of(one);
            if !each.iter().all(|one| picks.contains(one)) {
                left.push(Sx::new(one));
            }
        }
        let picks = picks.into_iter().map(Sx::new).collect();
        Ok(Some(ReadAs { picks, left }))
    }
}

/// A value read off what is asked of it.
pub struct ReadAs<'s> {
    /// What picks it: some value meets all of them at any inputs.
    pub picks: Vec<Sx<'s, BoolS>>,
    /// What is asked of it that is none of those.
    pub left: Vec<Sx<'s, BoolS>>,
}

/// A part of the value that is read off, by its variable.
#[derive(Clone, Copy)]
struct Part {
    of: TermId,
    /// The least value of its type.
    least: Option<TermId>,
}

/// A binder what is said stands under: its variable and the set it is of, none
/// where what is said reads that set too.
type Binder = (TermId, Option<TermId>);

/// One statement what is asked holds through.
#[derive(Clone)]
struct Said {
    under: Vec<Binder>,
    /// What it does not hold beside.
    unless: Vec<TermId>,
    holds: TermId,
}

/// What each term reads of a few variables.
struct Reads<'v> {
    of: &'v [TermId],
    known: HashMap<TermId, bool>,
}

impl<'v> Reads<'v> {
    fn of(of: &'v [TermId]) -> Reads<'v> {
        let known = HashMap::new();
        Reads { of, known }
    }

    /// Whether `root` reads one of them.
    fn is<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, root: TermId) -> bool {
        let mut todo = vec![(root, false)];
        while let Some((t, parts_known)) = todo.pop() {
            if self.known.contains_key(&t) {
                continue;
            }
            if self.of.contains(&t) {
                self.known.insert(t, true);
                continue;
            }
            let node = &store.get(t).node;
            let mut parts = Store::<K>::parts(node);
            parts.extend(store.hidden_pred(node).map(|(_, pred)| pred));
            if !parts_known && !parts.is_empty() {
                todo.push((t, true));
                todo.extend(parts.into_iter().map(|part| (part, false)));
                continue;
            }
            let reads = parts.iter().any(|part| self.known.get(part) == Some(&true));
            self.known.insert(t, reads);
        }
        self.known.get(&root) == Some(&true)
    }
}

/// Which terms read one variable, each looked at once.
pub struct ReadsOf<'s> {
    of: Term<'s>,
    known: HashMap<TermId, bool>,
}

impl<'s> ReadsOf<'s> {
    /// What reads `of`. None where that is no variable.
    pub fn variable<K: Clone + Eq + Hash>(
        engine: &Engine<'s, K>,
        of: Term<'s>,
    ) -> Option<ReadsOf<'s>> {
        let is_variable = matches!(engine.store.get(of.id()).node, Node::Own(_));
        let known = HashMap::new();
        is_variable.then_some(ReadsOf { of, known })
    }

    /// Whether `term` reads it.
    pub fn reads<K: Clone + Eq + Hash>(&mut self, engine: &Engine<'s, K>, term: Term<'s>) -> bool {
        let of = [self.of.id()];
        let known = std::mem::take(&mut self.known);
        let mut reads = Reads { of: &of, known };
        let is_read = reads.is(engine.store, term.id());
        self.known = reads.known;
        is_read
    }
}

/// A collection that is read off by what is said of each key of it.
#[derive(Clone, Copy)]
struct Keyed {
    of: TermId,
    /// The set of its keys, or of what a list holds.
    keys: TermId,
    map: Option<MapSort>,
}

/// How a map or a set is read at one key.
#[derive(Clone, Copy)]
struct Held {
    /// Whether the key is one of it.
    is_key: TermId,
    /// What a map holds under it.
    value: Option<TermId>,
}

/// The value as it is read off.
struct ReadOff<'a, K> {
    store: &'a mut Store<K>,
    name: &'a mut dyn FnMut() -> K,
    /// The inputs that what is asked reads.
    inputs: Vec<TermId>,
    /// The parts that are not read off yet.
    open: Vec<TermId>,
    /// The number of each key the terms are read at.
    context: Vec<usize>,
    /// What holds of each name of its own.
    facts: Vec<TermId>,
    /// The number of the next bound variable.
    bound: usize,
}

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// What picks each part of `whole` as `asked` states it, in the terms of `asked`.
    /// None where no part is read off.
    fn picked(&mut self, asked: TermId, whole: Part) -> Result<Option<Vec<TermId>>, Unanswered> {
        let (mut asked, mut parts) = (asked, vec![whole]);
        // By the variable put for a field, what reads it.
        let mut fields_of: Vec<(TermId, TermId)> = Vec::new();
        let mut is_read = false;
        while !parts.is_empty() {
            self.open = parts.iter().map(|part| part.of).collect();
            let said = self.said(asked);
            let mut done = None;
            for (nth, part) in parts.iter().enumerate() {
                if let Some(term) = self.stated(part.of, &said)? {
                    done = Some((nth, Some(term)));
                    break;
                }
            }
            if done.is_none()
                && let Some(nth) = parts.iter().position(|part| self.is_record(part.of))
            {
                let part = parts.remove(nth);
                let (made, fields) = self.made(part, 0)?;
                let reads = self.store.data(self.store.sort(part.of));
                let reads = reads.and_then(|data| data.variants().first().cloned());
                for (read, field) in reads.unwrap_or_default().into_iter().zip(&fields) {
                    fields_of.push((field.of, self.apply(read, part.of)?));
                }
                asked = self.put(asked, (part.of, 0), made, &fields)?;
                parts.splice(nth..nth, fields);
                continue;
            }
            for (nth, part) in parts.iter().enumerate() {
                if done.is_none() && self.by_place(*part, &said, DEEP)? {
                    done = Some((nth, None));
                }
            }
            for (nth, part) in parts.iter().enumerate() {
                if done.is_none() && self.by_member(*part, (&said, true), DEEP)?.is_some() {
                    done = Some((nth, None));
                }
            }
            for (nth, part) in parts.iter().enumerate() {
                if done.is_none() {
                    done = (self.by_case(*part, &said, DEEP)?).map(|term| (nth, Some(term)));
                }
            }
            is_read |= done.is_some();
            let (nth, term) = done.unwrap_or_else(|| {
                let least = parts[0].least;
                (0, least.or_else(|| self.plain(parts[0].of)))
            });
            let part = parts.remove(nth);
            if let Some(term) = term {
                let is_term = self.store.same(part.of, term)?;
                self.facts.push(is_term);
            }
        }
        let mut facts = std::mem::take(&mut self.facts);
        for (field, read) in fields_of.into_iter().rev() {
            for fact in &mut facts {
                *fact = self.store.subst(*fact, field, read)?;
            }
        }
        Ok(is_read.then_some(facts))
    }

    /// `whole` with a term for the variable of each of `parts`, as `asked` states them.
    fn settled(
        &mut self,
        (mut asked, mut whole): (TermId, TermId),
        mut parts: Vec<Part>,
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let around = self.open.clone();
        while !parts.is_empty() {
            self.open = around.clone();
            self.open.extend(parts.iter().map(|part| part.of));
            let said = self.said(asked);
            let mut done = None;
            for (nth, part) in parts.iter().enumerate() {
                if let Some(term) = self.stated(part.of, &said)? {
                    done = Some((nth, term));
                    break;
                }
            }
            if done.is_none()
                && let Some(nth) = parts.iter().position(|part| self.is_record(part.of))
            {
                let part = parts.remove(nth);
                let (made, fields) = self.made(part, 0)?;
                asked = self.put(asked, (part.of, 0), made, &fields)?;
                whole = self.store.subst(whole, part.of, made)?;
                parts.splice(nth..nth, fields);
                continue;
            }
            for (nth, part) in parts.iter().enumerate() {
                if done.is_none() {
                    done = self.by_member(*part, (&said, false), deep)?.map(|term| (nth, term));
                }
            }
            for (nth, part) in parts.iter().enumerate() {
                if done.is_none() {
                    done = self.by_case(*part, &said, deep)?.map(|term| (nth, term));
                }
            }
            let (nth, term) = match done {
                Some(done) => done,
                None => match parts[0].least.or_else(|| self.plain(parts[0].of)) {
                    Some(least) => (0, least),
                    None => {
                        self.open = around;
                        return Ok(None);
                    }
                },
            };
            let part = parts.remove(nth);
            asked = self.store.subst(asked, part.of, term)?;
            whole = self.store.subst(whole, part.of, term)?;
        }
        self.open = around;
        Ok(Some(whole))
    }

    fn is_record(&self, of: TermId) -> bool {
        let data = self.store.data(self.store.sort(of));
        data.is_some_and(|data| data.tag().is_none())
    }

    /// The least value of a sort that a term writes.
    fn plain(&mut self, of: TermId) -> Option<TermId> {
        let sort = self.store.sort(of);
        Some(match sort.0 {
            SortForm::Bool => self.store.konst(false),
            SortForm::Num(_) => self.store.int(0),
            SortForm::Set(set) => self.store.set_op(SetOp::listed(set), &[]),
            SortForm::Seq(seq) => self.store.listed(seq, &[]),
            SortForm::Map(map) => self.store.empty_map(map),
            _ => return None,
        })
    }

    /// The value of the variant at `place` that is made of a new variable for each
    /// field, with those.
    fn made(&mut self, part: Part, place: usize) -> Result<(TermId, Vec<Part>), Unanswered> {
        let sort = self.store.sort(part.of);
        let (SortForm::Any(any), Some(data)) = (sort.0, self.store.data(sort)) else {
            return Err(Defect::UNREAD.into());
        };
        let is_least = |least: TermId, store: &Store<K>| {
            let app = store.app(least);
            app.filter(|app| matches!(app.head(), Symbol::Make(head) if head.place == place))
                .map(|app| app.args().to_vec())
        };
        let least = part.least.and_then(|least| is_least(least, self.store));
        let reads = data.variants().get(place).ok_or(Defect::UNREAD)?.clone();
        let mut fields = Vec::with_capacity(reads.len());
        for (nth, read) in reads.iter().enumerate() {
            let sort = self.store.function(*read).result;
            let least = least.as_ref().and_then(|least| least.get(nth).copied());
            let of = self.named(sort);
            fields.push(Part { of, least });
        }
        let each: Vec<TermId> = fields.iter().map(|field| field.of).collect();
        let made = self.store.make(any, place, &each);
        Ok((made.map_err(|_| Defect::UNREAD)?, fields))
    }

    /// `asked` where the part `of` is `made`, the variant at `place` made of `fields`.
    fn put(
        &mut self,
        asked: TermId,
        (of, place): (TermId, usize),
        made: TermId,
        fields: &[Part],
    ) -> Result<TermId, Unanswered> {
        let data = self.store.data(self.store.sort(of)).cloned();
        let data = data.ok_or(Defect::UNREAD)?;
        let mut asked = asked;
        if let Some((tag, at)) = data.tagged(place) {
            let read = self.apply(tag, of)?;
            let at = match (at, self.store.sort(read).0) {
                (Value::Bool(holds), _) => self.store.konst(holds),
                (Value::Fin(at), SortForm::Fin(fin)) => {
                    let at: Option<FinValue> = fin.value(at);
                    self.store.value(at.ok_or(Defect::UNREAD)?)
                }
                _ => return Err(Defect::UNREAD.into()),
            };
            asked = self.store.subst(asked, read, at)?;
        }
        let reads = data.variants().get(place).ok_or(Defect::UNREAD)?;
        for (read, field) in reads.iter().zip(fields) {
            let read = self.apply(*read, of)?;
            asked = self.store.subst(asked, read, field.of)?;
        }
        Ok(self.store.subst(asked, of, made)?)
    }

    fn apply(&mut self, read: FnSym, of: TermId) -> Result<TermId, Unanswered> {
        let read = self.store.apply(read, &[of]);
        Ok(read.map_err(|_| Defect::UNREAD)?)
    }

    fn named(&mut self, sort: Sort) -> TermId {
        let key = (self.name)();
        self.store.var(sort, key)
    }

    fn local(&mut self, sort: Sort) -> TermId {
        self.bound += 1;
        self.store.local(sort, self.bound)
    }

    /// The statements `asked` holds through that read a part.
    fn said(&mut self, asked: TermId) -> Vec<Said> {
        let open = self.open.clone();
        let mut reads = Reads::of(&open);
        let mut found = Vec::new();
        let mut todo = vec![Said {
            under: Vec::new(),
            unless: Vec::new(),
            holds: asked,
        }];
        while let Some(said) = todo.pop() {
            if !reads.is(self.store, said.holds) {
                if said.unless.iter().any(|t| reads.is(self.store, *t)) {
                    found.push(said);
                }
                continue;
            }
            let node = self.store.get(said.holds).node.clone();
            let beside = |holds| Said {
                holds,
                ..said.clone()
            };
            match &node {
                Node::And(and) => {
                    todo.extend(and.parts().iter().rev().map(|part| beside(*part)));
                }
                Node::Or(or) => {
                    let each = self.split(&said, or.parts(), &mut reads);
                    match each {
                        Some(each) => todo.extend(each),
                        None => found.push(said),
                    }
                }
                Node::Not(not) => match self.store.get(not.of()).node.clone() {
                    Node::Or(or) => {
                        for part in or.parts().iter().rev() {
                            let not = self.store.not(*part);
                            todo.push(beside(not));
                        }
                    }
                    Node::And(and) => {
                        let parts: Vec<TermId> =
                            and.parts().iter().map(|part| self.store.not(*part)).collect();
                        match self.split(&said, &parts, &mut reads) {
                            Some(each) => todo.extend(each),
                            None => found.push(said),
                        }
                    }
                    _ => found.push(said),
                },
                Node::Every(every) => {
                    let mut inner = beside(every.body());
                    if reads.is(self.store, every.set()) {
                        let is_in = self.member_in(every.var(), every.set(), &mut reads);
                        inner.unless.push(self.store.not(is_in));
                    }
                    inner.under.push((every.var(), Some(every.set())));
                    todo.push(inner);
                }
                _ => found.push(said),
            }
        }
        found
    }

    /// The statements that the join of `parts` is, where one part alone reads what is
    /// open or where a truth picks one of two.
    fn split(&mut self, said: &Said, parts: &[TermId], reads: &mut Reads<'_>) -> Option<Vec<Said>> {
        let (open, rest): (Vec<TermId>, Vec<TermId>) =
            (parts.iter()).partition(|part| reads.is(self.store, **part));
        let mut unless = said.unless.clone();
        unless.extend(rest);
        match open.as_slice() {
            [holds] => Some(vec![Said {
                holds: *holds,
                unless,
                under: said.under.clone(),
            }]),
            [one, other] => {
                let (one, other) = (self.store.conjuncts(*one), self.store.conjuncts(*other));
                let pick = one.iter().copied().find(|part| {
                    !reads.is(self.store, *part) && {
                        let not = self.store.not(*part);
                        other.contains(&not)
                    }
                })?;
                let not = self.store.not(pick);
                let mut each = Vec::new();
                for (parts, taken, unless_it) in [(other, not, pick), (one, pick, not)] {
                    let rest = parts.into_iter().filter(|part| *part != taken);
                    let mut unless = unless.clone();
                    unless.push(unless_it);
                    each.push(Said {
                        holds: self.store.and(rest),
                        unless,
                        under: said.under.clone(),
                    });
                }
                Some(each)
            }
            _ => None,
        }
    }

    /// That `member` is in `set`, by the sets it is made of where those read what is
    /// open.
    fn member_in(&mut self, member: TermId, set: TermId, reads: &mut Reads<'_>) -> TermId {
        let app = self.store.app(set).map(|app| (app.head(), app.args().to_vec()));
        match app {
            Some((Symbol::Set(SetOp::Combined(how)), args)) if reads.is(self.store, set) => {
                let a = self.member_in(member, args[0], reads);
                let b = self.member_in(member, args[1], reads);
                match how {
                    Combine::Union => self.store.or([a, b]),
                    Combine::Inter => self.store.and([a, b]),
                    Combine::Without => {
                        let not = self.store.not(b);
                        self.store.and([a, not])
                    }
                }
            }
            _ => self.store.in_set(member, set),
        }
    }

    /// `holds` for each value of the binders `under`: none where one is of a set that
    /// is read off too.
    fn for_each(&mut self, under: &[Binder], mut holds: TermId) -> Option<TermId> {
        for (var, set) in under.iter().rev() {
            holds = self.store.every((*set)?, *var, holds);
        }
        Some(holds)
    }

    /// All that is said of the part `of` and of no other.
    fn of_part(&mut self, of: TermId, said: &[Said]) -> Option<TermId> {
        let others: Vec<TermId> = self.open.iter().copied().filter(|t| *t != of).collect();
        let own = [of];
        let (mut reads, mut beside) = (Reads::of(&own), Reads::of(&others));
        let mut all = Vec::new();
        for one in said {
            let mut parts = one.unless.clone();
            parts.push(one.holds);
            let sets = one.under.iter().filter_map(|(_, set)| *set);
            let is_other = (parts.iter().copied().chain(sets)).any(|t| beside.is(self.store, t));
            if is_other || !parts.iter().any(|t| reads.is(self.store, *t)) {
                continue;
            }
            let holds = self.store.or(parts);
            all.extend(self.for_each(&one.under, holds));
        }
        (!all.is_empty()).then(|| self.store.and(all))
    }

    /// The term that what is said has the part `of` be: the one it is said to be whatever
    /// else, or of what is no collection and has no variants, the first stated with
    /// which what is said holds.
    fn stated(&mut self, of: TermId, said: &[Said]) -> Result<Option<TermId>, Unanswered> {
        let open = self.open.clone();
        let mut reads = Reads::of(&open);
        for one in said {
            if let (Node::Same(same), true, true) = (
                &self.store.get(one.holds).node,
                one.under.is_empty(),
                one.unless.is_empty(),
            ) {
                let (a, b) = same.sides();
                for (side, term) in [(a, b), (b, a)] {
                    if side == of && !reads.is(self.store, term) {
                        return Ok(Some(term));
                    }
                }
            }
        }
        let sort = self.store.sort(of);
        let is_made = match sort.0 {
            SortForm::Set(_) | SortForm::Map(_) => true,
            SortForm::Seq(seq) => self.store.element_of(seq) != Sort::CHAR,
            SortForm::Any(_) => self.store.data(sort).is_some_and(|data| data.tag().is_some()),
            _ => false,
        };
        let Some(holds) = self.of_part(of, said).filter(|_| !is_made) else {
            return Ok(None);
        };
        if sort == Sort::BOOL {
            // Where false does not do, true does if anything does.
            let no = self.store.konst(false);
            let fails = self.store.subst(holds, of, no)?;
            return Ok(Some(self.store.not(fails)));
        }
        let beside = self.beside(of, holds)?;
        self.first_met(of, holds, &beside)
    }

    /// What `holds` has `of` be under a condition, where that is so, and else the first
    /// of `terms` with which `holds` does where `of` is it, the last where none is.
    fn first_met(
        &mut self,
        of: TermId,
        holds: TermId,
        terms: &[TermId],
    ) -> Result<Option<TermId>, Unanswered> {
        let mut musts = self.musts(of, holds)?;
        let is_must = |term: &TermId| musts.iter().any(|(_, value)| value == term);
        let others: Vec<TermId> = terms.iter().copied().filter(|t| !is_must(t)).collect();
        let mut found = match others.last().copied() {
            Some(last) => last,
            None => match musts.pop() {
                Some((_, value)) => value,
                None => return Ok(None),
            },
        };
        for term in others.iter().rev().skip(1) {
            let met = self.store.subst(holds, of, *term)?;
            found = self.store.choice(met, *term, found);
        }
        for (is_so, value) in musts.into_iter().rev() {
            found = self.store.choice(is_so, value, found);
        }
        Ok(Some(found))
    }

    /// Each value that `holds` has `of` be, with the condition under which it does.
    fn musts(
        &mut self,
        of: TermId,
        holds: TermId,
    ) -> Result<Vec<(TermId, TermId)>, Unanswered> {
        let holds = self.store.read_made(holds)?;
        let around = self.open.clone();
        if !self.open.contains(&of) {
            self.open.push(of);
        }
        let said = self.said(holds);
        let open = std::mem::replace(&mut self.open, around);
        let (own, mut all) = ([of], Reads::of(&open));
        let mut reads = Reads::of(&own);
        let mut found: Vec<(TermId, TermId)> = Vec::new();
        for one in said {
            let Node::Same(same) = &self.store.get(one.holds).node else {
                continue;
            };
            let (a, b) = same.sides();
            if !one.under.is_empty() || one.unless.iter().any(|t| all.is(self.store, *t)) {
                continue;
            }
            let mut values = Vec::new();
            self.paired((of, a), b, &mut reads, &mut values)?;
            self.paired((of, b), a, &mut reads, &mut values)?;
            values.retain(|value| {
                let free = &self.store.get(*value).free;
                let is_closed = free.iter().all(|number| self.context.contains(number));
                let is_of = self.store.sort(*value) == self.store.sort(of);
                is_closed && is_of && !all.is(self.store, *value)
            });
            let Some(value) = values.first() else {
                continue;
            };
            let is_none = self.store.or(one.unless);
            let is_so = self.store.not(is_none);
            found.push((is_so, *value));
            if self.store.truth_of(is_so) == Some(true) {
                break;
            }
        }
        Ok(found)
    }

    /// The values that `holds` states of the variable `of`.
    fn values(
        &mut self,
        (holds, of): (TermId, TermId),
        deep: usize,
    ) -> Result<Vec<TermId>, Unanswered> {
        let around = self.open.clone();
        self.open.push(of);
        let mut values = self.beside(of, holds)?;
        self.open = around;
        // A term that a truth is beside may be one part of what it is.
        if values.is_empty() || self.store.sort(of) == Sort::BOOL {
            values.clear();
            let part = Part { of, least: None };
            let made = self.settled((holds, of), vec![part], deep)?;
            values.extend(made.filter(|made| !values.contains(made)));
        }
        Ok(values)
    }

    /// Picks the list `part` place by place, where its length is stated: each place holds
    /// the first value stated of it with which what is said there holds. False where
    /// its length or no value of it is stated.
    fn by_place(
        &mut self,
        part: Part,
        said: &[Said],
        deep: usize,
    ) -> Result<bool, Unanswered> {
        let Some((Keyed { of, keys, .. }, item)) = self.keyed(part.of)? else {
            return Ok(false);
        };
        let SortForm::Seq(sort) = self.store.sort(of).0 else {
            return Ok(false);
        };
        let length = self.store.seq_op(SeqOp::Length, &[of]);
        let length = length.map_err(|_| Defect::UNREAD)?;
        let Some(count) = self.count_of(of, length, said)? else {
            return Ok(false);
        };
        let at = self.local(Sort::INT);
        let value = self.named(item);
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut all = Vec::new();
        for one in said {
            let mut one = one.clone();
            // What is said of each member is said of what each place holds.
            let of_each = one.under.iter().position(|(_, set)| *set == Some(keys));
            if let Some(nth) = of_each {
                let (var, _) = one.under.remove(nth);
                let is_member = self.store.in_set(var, keys);
                let is_none = self.store.not(is_member);
                one.unless.retain(|part| *part != is_none);
                one = self.at(one, var, value)?;
            }
            one = self.at(one, length, count)?;
            if let Some(place) = self.one_place(&one, of, &mut reads) {
                let there = self.store.seq_built(sort, SeqOp::At, &[of, place]);
                one = self.at(one, there, value)?;
                let (mut puts, mut where_so) = (Vec::new(), Vec::new());
                self.matched(place, at, &mut one.under, &mut puts, &mut where_so)?;
                for so in where_so {
                    one.unless.push(self.store.not(so));
                }
                for (var, with) in puts {
                    one = self.at(one, var, with)?;
                }
            } else if of_each.is_none() {
                continue;
            }
            let mut parts = one.unless;
            parts.push(one.holds);
            let sets: Vec<TermId> = one.under.iter().filter_map(|(_, set)| *set).collect();
            let open = self.open.clone();
            let mut open = Reads::of(&open);
            if parts.iter().chain(&sets).all(|t| !open.is(self.store, *t)) {
                let holds = self.store.or(parts);
                all.extend(self.for_each(&one.under, holds));
            }
        }
        let mut holds = self.store.and(all);
        let (zero, no) = (self.store.int(0), self.store.konst(false));
        for is_past in [self.store.below(at, zero)?, self.store.at_most(count, at)?] {
            holds = self.store.subst(holds, is_past, no)?;
        }
        self.context.extend(number(self.store, at));
        let mut values = self.drawn_at((value, holds), at)?;
        if values.is_empty() {
            values = self.values((holds, value), deep)?;
        }
        let held = self.first_met(value, holds, &values)?;
        self.context.pop();
        let is_long = self.store.same(length, count)?;
        let is_none = self.store.below(count, zero)?;
        let is_long = self.store.or([is_none, is_long]);
        self.facts.push(is_long);
        let Some(held) = held else {
            // Where nothing is said of what it holds, any value is held.
            return Ok(self.store.truth_of(holds) == Some(true));
        };
        self.of_each_member((of, keys), (held, at), count)?;
        let last = self.store.linear(count).plus(&Linear::constant(1.into()), (-1).into())?;
        let last = self.store.num(last);
        let set = self.store.set_sort(Sort::INT);
        let places = self.store.set_op(SetOp::range(set), &[zero, last]);
        let there = self.store.seq_built(sort, SeqOp::At, &[of, at]);
        let is_held = self.store.same(there, held)?;
        let each = self.store.every(places, at, is_held);
        self.facts.push(each);
        Ok(true)
    }

    /// Where the list `of` holds at each place `at` what `held` makes of the member of
    /// another list there, and is as long: that it holds that of each member, and of no
    /// other value.
    fn of_each_member(
        &mut self,
        (of, keys): (TermId, TermId),
        (held, at): (TermId, TermId),
        count: TermId,
    ) -> Result<(), Unanswered> {
        let own = [at];
        let mut reads = Reads::of(&own);
        let mut lists: Vec<(TermId, TermId)> = Vec::new();
        let mut seen = HashSet::new();
        let mut todo = vec![held];
        while let Some(t) = todo.pop() {
            if !reads.is(self.store, t) || !seen.insert(t) {
                continue;
            }
            let node = &self.store.get(t).node;
            if let Node::App(app) = node
                && let (Symbol::Seq(head), &[list, place]) = (app.head(), app.args())
                && (head.op, place) == (SeqOp::At, at)
            {
                lists.push((list, t));
                continue;
            }
            todo.extend(Store::<K>::parts(node));
        }
        let [(list, there)] = lists.as_slice() else {
            return Ok(());
        };
        let length = self.store.seq_op(SeqOp::Length, &[*list]);
        let Some((_, item)) = self.store.element_sort(*list) else {
            return Ok(());
        };
        let member = self.local(item);
        let made = self.store.subst(held, *there, member)?;
        let is_as_long = length.map_err(|_| Defect::UNREAD)? == count;
        if *list == of || !is_as_long || Reads::of(&own).is(self.store, made) {
            return Ok(());
        }
        let set = self.store.set_sort(item);
        let members = self.store.seq_op(SeqOp::Members(set), &[*list]);
        let members = members.map_err(|_| Defect::UNREAD)?;
        let is_in = self.store.in_set(made, keys);
        let all = self.store.every(members, member, is_in);
        let sort = self.store.sort(made);
        let value = self.local(sort);
        let is_made = self.store.same(value, made)?;
        let is_not = self.store.not(is_made);
        let none = self.store.every(members, member, is_not);
        let some = self.store.not(none);
        let only = self.store.every(keys, value, some);
        self.facts.extend([all, only]);
        Ok(())
    }

    /// `said` with `with` in the place of `t`.
    fn at(&mut self, said: Said, t: TermId, with: TermId) -> Result<Said, Unanswered> {
        let mut said = said;
        said.holds = self.store.subst(said.holds, t, with)?;
        for part in &mut said.unless {
            *part = self.store.subst(*part, t, with)?;
        }
        for set in said.under.iter_mut().filter_map(|(_, set)| set.as_mut()) {
            *set = self.store.subst(*set, t, with)?;
        }
        Ok(said)
    }

    /// The count that what is said of the length of the list `of` alone says it is.
    fn count_of(
        &mut self,
        of: TermId,
        length: TermId,
        said: &[Said],
    ) -> Result<Option<TermId>, Unanswered> {
        let count = self.named(Sort::INT);
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut all = Vec::new();
        for one in said {
            let one = self.at(one.clone(), length, count)?;
            if !reads.is(self.store, one.holds) {
                all.push(one);
            }
        }
        let around = self.open.clone();
        self.open.push(count);
        let mut found = None;
        if let Some(holds) = self.of_part(count, &all) {
            for one in self.beside(count, holds)? {
                // A bound of it is no count: with one more or one less it holds too.
                let mut is_count = true;
                for by in [1, -1] {
                    let by = Linear::constant(by.into());
                    let near = self.store.linear(one).plus(&by, 1.into())?;
                    let near = self.store.num(near);
                    let is_near = self.store.subst(holds, count, near)?;
                    is_count &= self.store.truth_of(is_near) == Some(false);
                }
                if is_count {
                    found = Some(one);
                    break;
                }
            }
        }
        self.open = around;
        Ok(found)
    }

    /// The one place that `said` reads the list `of` at, where it reads it no other way.
    fn one_place(&mut self, said: &Said, of: TermId, reads: &mut Reads<'_>) -> Option<TermId> {
        let mut found: Option<TermId> = None;
        let mut seen = HashSet::new();
        let mut todo = said.unless.clone();
        todo.push(said.holds);
        todo.extend(said.under.iter().filter_map(|(_, set)| *set));
        while let Some(t) = todo.pop() {
            if !reads.is(self.store, t) || !seen.insert(t) {
                continue;
            }
            let node = &self.store.get(t).node;
            if let Node::App(app) = node
                && let (Symbol::Seq(head), &[list, place]) = (app.head(), app.args())
                && head.op == SeqOp::At
                && list == of
            {
                if found.is_some_and(|found| found != place) || reads.is(self.store, place) {
                    return None;
                }
                found = Some(place);
                continue;
            }
            if t == of || self.store.hidden_pred(node).is_some() {
                return None;
            }
            todo.extend(Store::<K>::parts(node));
        }
        found
    }

    /// The terms that `holds` sets beside `of` for a member of a list, each for the
    /// member at the place `at` of that list.
    fn drawn_at(
        &mut self,
        (of, holds): (TermId, TermId),
        at: TermId,
    ) -> Result<Vec<TermId>, Unanswered> {
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut todo = vec![(holds, true)];
        while let Some((t, is_so)) = todo.pop() {
            if !reads.is(self.store, t) || !seen.insert((t, is_so)) {
                continue;
            }
            let node = self.store.get(t).node.clone();
            if let Node::Every(every) = &node
                && let Some(app) = self.store.app(every.set())
                && let (Symbol::Seq(head), &[list]) = (app.head(), app.args())
                && matches!(head.op, SeqOp::Members(_))
            {
                let item = self.store.seq_built(head.sort, SeqOp::At, &[list, at]);
                let there = self.store.subst(every.body(), every.var(), item)?;
                let around = self.open.clone();
                self.open.push(of);
                found.extend(self.beside_where(of, (there, is_so))?);
                self.open = around;
            }
            let is_so = is_so != matches!(node, Node::Not(_));
            let parts = Store::<K>::parts(&node).into_iter();
            todo.extend(parts.map(|part| (part, is_so)));
        }
        Ok(found)
    }

    /// The terms that `holds` sets beside `of`, which read no part that is open and no
    /// variable bound in `holds`.
    fn beside(&mut self, of: TermId, holds: TermId) -> Result<Vec<TermId>, Unanswered> {
        self.beside_where(of, (holds, true))
    }

    /// The same, of what is to hold or to fail.
    fn beside_where(
        &mut self,
        of: TermId,
        (said, is_so): (TermId, bool),
    ) -> Result<Vec<TermId>, Unanswered> {
        let open = self.open.clone();
        let (own, mut all) = ([of], Reads::of(&open));
        let mut reads = Reads::of(&own);
        let mut found: Vec<TermId> = Vec::new();
        let mut seen = HashSet::new();
        // Each term with whether it is to hold.
        let mut todo = vec![(self.store.read_made(said)?, is_so)];
        while let Some((t, is_so)) = todo.pop() {
            if !seen.insert((t, is_so)) || !reads.is(self.store, t) {
                continue;
            }
            let node = self.store.get(t).node.clone();
            let mut pairs = Vec::new();
            match &node {
                Node::Same(same) => {
                    let (a, b) = same.sides();
                    self.paired((of, a), b, &mut reads, &mut pairs)?;
                    self.paired((of, b), a, &mut reads, &mut pairs)?;
                }
                Node::AtMost(at_most) => {
                    let sides = at_most.sides();
                    let bound = if is_so { &sides.holds } else { &sides.fails };
                    let is_own = |t: &TermId| *t == of;
                    if let Some((_, sum)) = bounded(bound, &is_own)? {
                        pairs.push(self.store.num(sum));
                    }
                }
                _ => {}
            }
            for term in pairs {
                let is_closed = (self.store.get(term).free.iter())
                    .all(|number| self.context.contains(number));
                let is_of = self.store.sort(term) == self.store.sort(of);
                if is_closed && is_of && !all.is(self.store, term) && !found.contains(&term) {
                    found.push(term);
                }
            }
            let is_so = is_so != matches!(node, Node::Not(_));
            let parts = Store::<K>::parts(&node).into_iter().rev();
            todo.extend(parts.map(|part| (part, is_so)));
        }
        found.truncate(STATED);
        Ok(found)
    }

    /// What of `other` stands where `of` does in `side`, where the two are one.
    fn paired(
        &mut self,
        (of, side): (TermId, TermId),
        other: TermId,
        reads: &mut Reads<'_>,
        found: &mut Vec<TermId>,
    ) -> Result<(), Unanswered> {
        if side == of {
            found.push(other);
            return Ok(());
        }
        let made = self.store.app(side).and_then(|app| match app.head() {
            Symbol::Make(head) => Some((head.sort, head.place, app.args().to_vec())),
            _ => None,
        });
        let Some((sort, place, args)) = made else {
            return Ok(());
        };
        for (nth, arg) in args.into_iter().enumerate() {
            if reads.is(self.store, arg) {
                let field = self.field_of((sort, place, nth), other)?;
                self.paired((of, arg), field, reads, found)?;
            }
        }
        Ok(())
    }

    /// The field `nth` of `of` where it is of the variant at `place`.
    fn field_of(
        &mut self,
        (sort, place, nth): (AnySort, usize, usize),
        of: TermId,
    ) -> Result<TermId, Unanswered> {
        if let Some(app) = self.store.app(of)
            && matches!(app.head(), Symbol::Make(head) if head.place == place)
        {
            return Ok(app.args()[nth]);
        }
        if let Node::Ite(ite) = &self.store.get(of).node {
            let [cond, then, other] = ite.parts();
            let is_other = |t: TermId| {
                let app = self.store.app(t);
                app.is_some_and(
                    |app| matches!(app.head(), Symbol::Make(head) if head.place != place),
                )
            };
            // Of another variant it is read at no place that counts.
            if is_other(then) {
                return self.field_of((sort, place, nth), other);
            }
            if is_other(other) {
                return self.field_of((sort, place, nth), then);
            }
            let then = self.field_of((sort, place, nth), then)?;
            let other = self.field_of((sort, place, nth), other)?;
            return Ok(self.store.choice(cond, then, other));
        }
        let data = self.store.data(self.store.sort(of)).ok_or(Defect::UNREAD)?;
        let read = data.variants().get(place).and_then(|reads| reads.get(nth));
        let read = *read.ok_or(Defect::UNREAD)?;
        self.apply(read, of)
    }

    /// The first variant of the part with which what is said of it holds, each made of
    /// what is stated of its fields.
    fn by_case(
        &mut self,
        part: Part,
        said: &[Said],
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let data = self.store.data(self.store.sort(part.of));
        let count = match data {
            Some(data) if data.tag().is_some() && deep > 0 => data.variants().len(),
            _ => return Ok(None),
        };
        let Some(holds) = self.of_part(part.of, said) else {
            return Ok(None);
        };
        let mut cases = self.beside(part.of, holds)?;
        for place in 0..count.min(VARIANTS) {
            let (made, fields) = self.made(part, place)?;
            let there = self.put(holds, (part.of, place), made, &fields)?;
            if self.store.truth_of(there) != Some(false) {
                cases.extend(self.settled((there, made), fields, deep - 1)?);
            }
        }
        self.first_met(part.of, holds, &cases)
    }

    /// The map or the set that holds under each key what is said of that key: the part's
    /// own variable where `is_part`, else a name.
    fn by_member(
        &mut self,
        part: Part,
        (said, is_part): (&[Said], bool),
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let Some((read, key)) = self.keyed(part.of)? else {
            return Ok(None);
        };
        let (sort, map) = (self.store.sort(part.of), read.map);
        // What it holds under a key of another map is none of its own names.
        if !self.context.is_empty() {
            return Ok(None);
        }
        let at = self.local(key);
        let held = Held {
            is_key: self.named(Sort::BOOL),
            value: map.map(|map| self.named(self.store.entries_of(map).1)),
        };
        let stated = match self.of_part(part.of, said) {
            Some(holds) => Some((holds, self.beside(part.of, holds)?)),
            None => None,
        };
        let stated = stated.filter(|(_, terms)| !terms.is_empty());
        let is_own = is_part && stated.is_none();
        // What is said of its keys alone is so of it as it is said.
        let (mut all, mut others, mut of_keys) = (Vec::new(), Vec::new(), Vec::new());
        let own = held.value;
        let mut of_value = Reads::of(own.as_slice());
        for one in said {
            let Some(there) = self.at_key(read, one, at, held)? else {
                continue;
            };
            all.push(there);
            if of_value.is(self.store, there) {
                continue;
            }
            match self.of_keys(read, one).filter(|_| is_own) {
                Some(said) => of_keys.push(said),
                None => others.push(there),
            }
        }
        if all.is_empty() {
            return Ok(None);
        }
        let mut alone = all.clone();
        alone.retain(|there| !of_value.is(self.store, *there));
        let (holds, alone) = (self.store.and(all), self.store.and(alone));
        let (no, yes) = (self.store.konst(false), self.store.konst(true));
        let without = self.store.subst(holds, held.is_key, no)?;
        if self.store.truth_of(without) == Some(true) {
            // Nothing that is said has it hold a key.
            return match (stated, self.plain(part.of)) {
                (Some((holds, mut terms)), Some(plain)) => {
                    terms.push(plain);
                    self.first_of((part.of, is_part), holds, &terms)
                }
                _ => Ok(None),
            };
        }
        let with = self.store.subst(holds, held.is_key, yes)?;
        let alone = self.store.subst(alone, held.is_key, yes)?;
        let mut value = None;
        if let Some(of) = held.value {
            self.context.extend(number(self.store, at));
            let values = self.values((with, of), deep)?;
            value = self.first_met(of, with, &values)?;
            self.context.pop();
            if value.is_none() && of_value.is(self.store, with) {
                return Ok(None);
            }
        }
        let Some(reach) = self.reached(holds, at, key)? else {
            return Ok(None);
        };
        let own = if is_own { part.of } else { self.named(sort) };
        let Some((Keyed { keys, .. }, _)) = self.keyed(own)? else {
            return Ok(None);
        };
        if let SortForm::Seq(_) = sort.0 {
            // A list may hold each member once.
            let length = self.store.seq_op(SeqOp::Length, &[own]);
            let size = self.store.size(keys);
            let is_once = self.store.same(length.map_err(|_| Defect::UNREAD)?, size)?;
            self.facts.push(is_once);
        }
        let is_key = self.store.in_set(at, keys);
        let mut there = vec![self.store.in_set(at, reach)];
        for one in others {
            there.push(self.store.subst(one, held.is_key, is_key)?);
        }
        if let (Some(value), Some(map)) = (value, map) {
            let under = self.store.get_at(map, own, at);
            let under = under.map_err(|_| Defect::UNREAD)?;
            there.push(self.store.same(under, value)?);
        }
        self.facts.extend(of_keys);
        let there = self.store.and(there);
        let each = self.store.every(keys, at, there);
        self.facts.push(each);
        // A key is left out where what is said lets it be, or keeps it out.
        let (none, fails) = (self.store.not(is_key), self.store.not(alone));
        let is_left_out = self.store.or([without, fails]);
        let is_left_out = self.store.iff(none, is_left_out);
        let each = self.store.every(reach, at, is_left_out);
        self.facts.push(each);
        let Some((holds, mut terms)) = stated else {
            return Ok(Some(own));
        };
        terms.push(own);
        self.first_of((part.of, is_part), holds, &terms)
    }

    /// The first of `terms` with which `holds` does, given as what the variable `of` is
    /// where it is a part of what is read off.
    fn first_of(
        &mut self,
        (of, is_part): (TermId, bool),
        holds: TermId,
        terms: &[TermId],
    ) -> Result<Option<TermId>, Unanswered> {
        let first = self.first_met(of, holds, terms)?;
        if let (true, Some(first)) = (is_part, first) {
            let is_first = self.store.same(of, first)?;
            self.facts.push(is_first);
        }
        Ok(first)
    }

    /// How the collection `of` is read by its keys, with the sort of those. None where
    /// it is none, or a text.
    fn keyed(&mut self, of: TermId) -> Result<Option<(Keyed, Sort)>, Unanswered> {
        Ok(Some(match self.store.sort(of).0 {
            SortForm::Set(set) => {
                let (keys, map) = (of, None);
                (Keyed { of, keys, map }, self.store.member_of(set))
            }
            SortForm::Map(sort) => {
                let (keys, map) = (self.store.keys(sort, of), Some(sort));
                (Keyed { of, keys, map }, self.store.entries_of(sort).0)
            }
            SortForm::Seq(seq) if self.store.element_of(seq) != Sort::CHAR => {
                let member = self.store.element_of(seq);
                let set = self.store.set_sort(member);
                let keys = self.store.seq_op(SeqOp::Members(set), &[of]);
                let (keys, map) = (keys.map_err(|_| Defect::UNREAD)?, None);
                (Keyed { of, keys, map }, member)
            }
            _ => return Ok(None),
        }))
    }

    /// `said` as it is said, where it is said of each key of what is read.
    fn of_keys(&mut self, read: Keyed, said: &Said) -> Option<TermId> {
        let Keyed { of, keys, .. } = read;
        let (var, _) = *said.under.iter().find(|(_, set)| *set == Some(keys))?;
        let is_key = self.store.in_set(var, keys);
        let is_none = self.store.not(is_key);
        let mut parts = said.unless.clone();
        let count = parts.len();
        parts.retain(|part| *part != is_none);
        parts.push(said.holds);
        let holds = self.store.or(parts.iter().copied());
        let is_said = parts.len() == count && {
            let own = [of];
            let reads = Reads::of(&own).is(self.store, holds);
            !reads || self.one_key(holds, read) == Some(var)
        };
        if !is_said {
            return None;
        }
        self.for_each(&said.under, holds)
    }

    /// What `said` says of what the collection holds under `at`, where it reads it under
    /// one key alone.
    fn at_key(
        &mut self,
        read: Keyed,
        said: &Said,
        at: TermId,
        held: Held,
    ) -> Result<Option<TermId>, Unanswered> {
        let Keyed { of, keys, map } = read;
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut said = said.clone();
        // Two sets are one where they hold the same members.
        if let Node::Same(same) = &self.store.get(said.holds).node {
            let (a, b) = same.sides();
            if let Some((_, member)) = self.store.member_sort(a) {
                let var = self.local(member);
                let (a, b) = (
                    self.member_in(var, a, &mut reads),
                    self.member_in(var, b, &mut reads),
                );
                said.holds = self.store.iff(a, b);
                said.under.push((var, None));
            }
        }
        let mut parts = said.unless.clone();
        parts.push(said.holds);
        let holds = self.store.or(parts);
        let Some(key) = self.one_key(holds, read) else {
            return Ok(None);
        };
        let mut read = vec![(self.store.in_set(key, keys), held.is_key)];
        if let (Some(map), Some(value)) = (map, held.value) {
            let under = self.store.get_at(map, of, key);
            read.push((under.map_err(|_| Defect::UNREAD)?, value));
        }
        let (mut holds, mut under) = (holds, said.under);
        for (atom, with) in read {
            holds = self.store.subst(holds, atom, with)?;
            for set in under.iter_mut().filter_map(|(_, set)| set.as_mut()) {
                *set = self.store.subst(*set, atom, with)?;
            }
        }
        // A binder of the keys themselves is of what the statement says they are.
        for (_, set) in &mut under {
            *set = set.filter(|set| !reads.is(self.store, *set));
        }
        let (mut puts, mut where_so) = (Vec::new(), Vec::new());
        self.matched(key, at, &mut under, &mut puts, &mut where_so)?;
        let mut unless = Vec::with_capacity(where_so.len());
        for so in where_so {
            unless.push(self.store.not(so));
        }
        unless.push(holds);
        let mut holds = self.store.or(unless);
        for (var, with) in puts {
            holds = self.store.subst(holds, var, with)?;
            for (_, set) in &mut under {
                if let Some(set) = set {
                    *set = self.store.subst(*set, var, with)?;
                }
            }
        }
        let open = self.open.clone();
        let mut open = Reads::of(&open);
        let sets = under.iter().filter_map(|(_, set)| *set);
        if (sets.chain([holds])).any(|t| open.is(self.store, t)) {
            return Ok(None);
        }
        let free = &self.store.get(holds).free;
        if under.iter().any(|(var, set)| {
            set.is_none() && number(self.store, *var).is_some_and(|own| free.contains(&own))
        }) {
            return Ok(None);
        }
        under.retain(|(_, set)| set.is_some());
        Ok(self.for_each(&under, holds))
    }

    /// The one key that `holds` reads the collection at, where it reads it no other way.
    fn one_key(&mut self, holds: TermId, read: Keyed) -> Option<TermId> {
        let Keyed { of, keys, .. } = read;
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut found: Option<TermId> = None;
        let mut seen = HashSet::new();
        let mut todo = vec![holds];
        while let Some(t) = todo.pop() {
            if !reads.is(self.store, t) || !seen.insert(t) {
                continue;
            }
            let node = &self.store.get(t).node;
            if let Node::App(app) = node
                && let &[a, b] = app.args()
            {
                let key = match app.head() {
                    Symbol::Member if b == keys => Some(a),
                    Symbol::Map(_) if a == of => Some(b),
                    _ => None,
                };
                if let Some(key) = key {
                    if found.is_some_and(|found| found != key) || reads.is(self.store, key) {
                        return None;
                    }
                    found = Some(key);
                    continue;
                }
            }
            if t == of || t == keys || self.store.hidden_pred(node).is_some() {
                return None;
            }
            todo.extend(Store::<K>::parts(node));
        }
        found
    }

    /// What each variable of `under` is where `term` is `at`, and what else must be so
    /// for the two to be one.
    fn matched(
        &mut self,
        term: TermId,
        at: TermId,
        under: &mut Vec<Binder>,
        puts: &mut Vec<(TermId, TermId)>,
        where_so: &mut Vec<TermId>,
    ) -> Result<(), Unanswered> {
        if let Some(nth) = under.iter().position(|(var, _)| *var == term) {
            let (var, set) = under.remove(nth);
            puts.push((var, at));
            if let Some(set) = set
                && self.store.universe_of(set).is_none()
            {
                where_so.push(self.store.in_set(at, set));
            }
            return Ok(());
        }
        let made = self.store.app(term).and_then(|app| match app.head() {
            Symbol::Make(head) => Some((head.sort, head.place, app.args().to_vec())),
            _ => None,
        });
        let data = self.store.data(self.store.sort(term)).cloned();
        let (Some((sort, place, args)), Some(data)) = (made, data) else {
            where_so.push(self.store.same(term, at)?);
            return Ok(());
        };
        if let Some((tag, value)) = data.tagged(place) {
            let tag = self.apply(tag, at)?;
            let is_it = match (value, self.store.sort(tag).0) {
                (Value::Bool(true), _) => tag,
                (Value::Bool(false), _) => self.store.not(tag),
                (Value::Fin(value), SortForm::Fin(fin)) => {
                    let value = fin.value(value).ok_or(Defect::UNREAD)?;
                    self.store.is(tag, value)
                }
                _ => return Err(Defect::UNREAD.into()),
            };
            where_so.push(is_it);
        }
        for (nth, arg) in args.into_iter().enumerate() {
            let field = self.field_of((sort, place, nth), at)?;
            self.matched(arg, field, under, puts, where_so)?;
        }
        Ok(())
    }

    /// A set of the keys of the sort that the inputs hold, and of those `holds` sets
    /// beside `at`: none where there are none.
    fn reached(
        &mut self,
        holds: TermId,
        at: TermId,
        key: Sort,
    ) -> Result<Option<TermId>, Unanswered> {
        let mut near = Near {
            key,
            set: self.store.set_sort(key),
            sets: Vec::new(),
            keys: Vec::new(),
            drawn: Vec::new(),
        };
        let mut seen = HashSet::new();
        let mut todo: Vec<(TermId, Vec<(TermId, TermId)>)> = vec![(holds, Vec::new())];
        let own = [at];
        let mut reads = Reads::of(&own);
        while let Some((t, under)) = todo.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = self.store.get(t).node.clone();
            if self.store.get(t).free.is_empty() && !matches!(node, Node::Constant(_)) {
                self.near_all(t, &mut near)?;
            }
            let mut inner = under.clone();
            match &node {
                Node::Every(every) => inner.push((every.var(), every.set())),
                Node::Same(same) => {
                    let (a, b) = same.sides();
                    let mut keys = Vec::new();
                    self.paired((at, a), b, &mut reads, &mut keys)?;
                    self.paired((at, b), a, &mut reads, &mut keys)?;
                    for key in keys {
                        self.near_key(key, &under, &mut near);
                    }
                }
                _ => {}
            }
            let parts = Store::<K>::parts(&node);
            todo.extend(parts.into_iter().map(|part| (part, inner.clone())));
        }
        for input in self.inputs.clone() {
            self.near_in(input, &mut Vec::new(), DEEP, &mut near)?;
        }
        Ok(self.union(near))
    }

    /// The set of all that `near` holds.
    fn union(&mut self, near: Near) -> Option<TermId> {
        let Near {
            set,
            mut sets,
            mut keys,
            drawn,
            ..
        } = near;
        if !drawn.is_empty() {
            let own = self.named(set.sort());
            for (key, under) in drawn.into_iter().take(REACH) {
                let mut holds = self.store.in_set(key, own);
                for (var, of) in under.into_iter().rev() {
                    holds = self.store.every(of, var, holds);
                }
                self.facts.push(holds);
            }
            sets.push(own);
        }
        keys.truncate(REACH);
        if !keys.is_empty() {
            sets.push(self.store.set_op(SetOp::listed(set), &keys));
        }
        let mut each = sets.into_iter();
        let mut all = each.next()?;
        for one in each {
            let union = SetOp::Combined(Combine::Union);
            all = self.store.set_op(union, &[all, one]);
        }
        Some(all)
    }

    /// Adds the collection `t` where it holds keys.
    fn near_all(&mut self, t: TermId, near: &mut Near) -> Result<(), Unanswered> {
        let set = match self.store.sort(t).0 {
            SortForm::Set(_) => t,
            SortForm::Seq(seq) if self.store.element_of(seq) == near.key => {
                let members = self.store.seq_op(SeqOp::Members(near.set), &[t]);
                members.map_err(|_| Defect::UNREAD)?
            }
            SortForm::Map(map) if self.store.entries_of(map).0 == near.key => {
                self.store.keys(map, t)
            }
            _ => return Ok(()),
        };
        let is_near = self.store.sort(set) == near.set.sort();
        if is_near && self.store.universe_of(set).is_none() && !near.sets.contains(&set) {
            near.sets.push(set);
        }
        Ok(())
    }

    /// Adds the key `term`, of each value of the binders it reads.
    fn near_key(&mut self, term: TermId, under: &[(TermId, TermId)], near: &mut Near) {
        let mut open: Vec<usize> = self.store.get(term).free.to_vec();
        let mut read = Vec::new();
        for (var, set) in under.iter().rev() {
            let own = number(self.store, *var);
            if own.is_some_and(|own| open.contains(&own)) {
                if self.store.universe_of(*set).is_some() {
                    return;
                }
                open.retain(|one| Some(*one) != own);
                open.extend(self.store.get(*set).free.iter().copied());
                read.push((*var, *set));
            }
        }
        read.reverse();
        if !open.is_empty() {
            return;
        }
        if read.is_empty() {
            if !near.keys.contains(&term) {
                near.keys.push(term);
            }
        } else if !near.drawn.iter().any(|(one, of)| *one == term && *of == read) {
            near.drawn.push((term, read));
        }
    }

    /// Adds each key that a value of the type of `term` holds, at most `deep` down.
    fn near_in(
        &mut self,
        term: TermId,
        under: &mut Vec<(TermId, TermId)>,
        deep: usize,
        near: &mut Near,
    ) -> Result<(), Unanswered> {
        let sort = self.store.sort(term);
        if sort == near.key {
            self.near_key(term, under, near);
            return Ok(());
        }
        if deep == 0 || !self.may_hold(sort, near.key, deep) {
            return Ok(());
        }
        if self.store.get(term).free.is_empty() {
            self.near_all(term, near)?;
        }
        let set = match sort.0 {
            SortForm::Any(_) => {
                let data = self.store.data(sort).cloned();
                let reads = data.into_iter().flat_map(|data| data.variants().concat());
                for read in reads.collect::<Vec<_>>() {
                    let field = self.apply(read, term)?;
                    self.near_in(field, under, deep - 1, near)?;
                }
                return Ok(());
            }
            SortForm::Set(_) => term,
            SortForm::Seq(seq) => {
                let set = self.store.set_sort(self.store.element_of(seq));
                let members = self.store.seq_op(SeqOp::Members(set), &[term]);
                members.map_err(|_| Defect::UNREAD)?
            }
            SortForm::Map(map) => self.store.keys(map, term),
            _ => return Ok(()),
        };
        let member = self.store.member_sort(set).ok_or(Defect::UNREAD)?.1;
        let is_known = member == near.key && under.is_empty();
        let var = self.local(member);
        under.push((var, set));
        if !is_known {
            self.near_in(var, under, deep - 1, near)?;
        }
        if let SortForm::Map(map) = sort.0 {
            let value = self.store.get_at(map, term, var);
            let value = value.map_err(|_| Defect::UNREAD)?;
            self.near_in(value, under, deep - 1, near)?;
        }
        under.pop();
        Ok(())
    }

    /// Whether a value of the sort may hold one of `key`, at most `deep` down.
    fn may_hold(&self, sort: Sort, key: Sort, deep: usize) -> bool {
        if sort == key {
            return true;
        }
        let Some(deep) = deep.checked_sub(1) else {
            return false;
        };
        match sort.0 {
            SortForm::Any(_) => self.store.data(sort).is_some_and(|data| {
                let mut reads = data.variants().iter().flatten();
                reads.any(|read| self.may_hold(self.store.function(*read).result, key, deep))
            }),
            SortForm::Set(set) => self.may_hold(self.store.member_of(set), key, deep),
            SortForm::Seq(seq) => self.may_hold(self.store.element_of(seq), key, deep),
            SortForm::Map(map) => {
                let (of, value) = self.store.entries_of(map);
                self.may_hold(of, key, deep) || self.may_hold(value, key, deep)
            }
            _ => false,
        }
    }
}

/// The keys of one sort that a map or a set may hold.
struct Near {
    key: Sort,
    set: SetSort,
    /// Sets of them.
    sets: Vec<TermId>,
    /// Some of them.
    keys: Vec<TermId>,
    /// A key for each value of a few binders.
    drawn: Vec<(TermId, Vec<(TermId, TermId)>)>,
}
