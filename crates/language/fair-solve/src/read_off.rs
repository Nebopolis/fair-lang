//! A value read off what is asked of it: facts that some value meets whatever the
//! inputs are. A part that is said to be a term under a condition is that term there,
//! and else the first term stated beside it with which what is asked of that part alone
//! holds. What is asked of a map, a set or a list speaks of one key or place at a time,
//! so it holds under each what is stated there, over the keys that the inputs reach.
//! Nothing says that all that is asked holds of the value: whoever asks shows it.
//!
//! The facts rule nothing out: each part is picked once, by terms of the inputs and of
//! the parts picked before it, and the keys of a collection are those of a finite set
//! that meet a condition which reads nothing of the collection.

use std::hash::Hash;

use crate::answer::{Defect, Unanswered};
use crate::engine::Engine;
use crate::store::handle::Term;
use crate::store::head::{SetOp, Symbol};
use crate::store::sort::held::{FinValue, FnSym, Sort};
use crate::store::sort::{BoolS, SortForm, Sx, TermId};
use crate::store::term::Store;
use crate::store::value::Value;

pub(crate) use said::Reads;
pub use said::ReadsOf;
use said::Said;

mod keys;
mod place;
mod reach;
mod said;
mod stated;

/// The most variants of one part that are read.
const VARIANTS: usize = 6;

/// How deep in a part the parts of its variants are read.
const DEEP: usize = 3;

/// The first number of a variable bound here, past those of what is asked.
const BOUND: usize = 1 << 20;

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// What picks a value of the variable `of` at any inputs `takes`, read off `asked`:
    /// some value of it meets all of them, whatever the inputs are. A part that nothing
    /// is read off of is that of `least`, or where there is none the least that a term
    /// writes. None where no part is read off.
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
        let (of, least) = (of.id(), least.map(Term::id));
        let picks = reading.picked(asked.id(), Part { of, least })?;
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
                    done = self
                        .by_member(*part, (&said, false), deep)?
                        .map(|term| (nth, term));
                }
            }
            for (nth, part) in parts.iter().enumerate() {
                if done.is_none() {
                    done = self.by_case(*part, &said, deep)?.map(|term| (nth, term));
                }
            }
            let least = parts[0].least;
            let done = done.or_else(|| Some((0, least.or_else(|| self.plain(parts[0].of))?)));
            let Some((nth, term)) = done else {
                self.open = around;
                return Ok(None);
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
}
