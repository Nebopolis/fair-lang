//! What a model gives some terms, stated again as facts about them.

use std::collections::HashMap;
use std::hash::Hash;

use fair_base::OutOfRange;
use fair_lang_base::Rational;

use super::head::SeqOp;
use super::sort::held::Sort;
use super::sort::{SortForm, TermId};
use super::term::Store;
use super::value::Value;
use crate::answer::{Defect, Unanswered};
use crate::linear::Linear;

/// The term that stands for each value no term writes, by its sort.
pub(crate) type Names = HashMap<(Sort, Value), TermId>;

impl<K: Clone + Eq + Hash> Store<K> {
    /// What `valued` gives each term, as facts, and whether one is or holds a
    /// number or is a time point. Another model gives the facts exactly where it
    /// gives the terms the same values, whichever opaque values and time points
    /// those are.
    pub(crate) fn diagram(
        &mut self,
        valued: &[(TermId, Value)],
    ) -> Result<(Vec<TermId>, bool), Unanswered> {
        let mut stating = Stating {
            store: self,
            facts: Vec::new(),
            numbers: false,
            names: Names::new(),
            apart: Vec::new(),
            members: Vec::new(),
            first: None,
        };
        let stated = stating.all(valued);
        let numbers = stating.numbers;
        let facts = stating.closed();
        stated.map(|()| (facts, numbers))
    }
}

/// The facts stated so far.
struct Stating<'a, K> {
    store: &'a mut Store<K>,
    facts: Vec<TermId>,
    numbers: bool,
    names: Names,
    /// The name of each opaque value, no two of which are one.
    apart: Vec<TermId>,
    /// Each member bound to name what a set holds, with that set, the outermost
    /// first.
    members: Vec<(TermId, TermId)>,
    /// The first time point and its value, which each other is a gap from.
    first: Option<(TermId, Rational)>,
}

impl<K: Clone + Eq + Hash> Stating<'_, K> {
    fn all(&mut self, valued: &[(TermId, Value)]) -> Result<(), Unanswered> {
        // A term names an opaque value before a member of a set has to.
        let holds_set = |value: &Value| value.holds(&|part| matches!(part, Value::Set(_)));
        let (sets, plain): (Vec<_>, Vec<_>) =
            valued.iter().partition(|(_, value)| holds_set(value));
        for (t, value) in plain.into_iter().chain(sets) {
            self.state(*t, value)?;
        }
        for (at, a) in self.apart.iter().enumerate() {
            for b in &self.apart[at + 1..] {
                if self.store.sort(*a) == self.store.sort(*b) {
                    let same = self.store.same(*a, *b)?;
                    self.facts.push(self.store.not(same));
                }
            }
        }
        Ok(())
    }

    /// States that `t` is `value`.
    fn state(&mut self, t: TermId, value: &Value) -> Result<(), Unanswered> {
        let sort = self.store.sort(t);
        match (sort.0, value) {
            (SortForm::Bool, Value::Bool(holds)) => {
                self.facts.push(if *holds { t } else { self.store.not(t) });
            }
            (SortForm::Fin(fin), Value::Fin(index)) => {
                let value = fin.value(*index).ok_or(Defect::UNREAD)?;
                self.facts.push(self.store.is(t, value));
            }
            (SortForm::Num(_), Value::Num(q)) => {
                self.numbers = true;
                let n = self.store.num(Linear::constant(*q));
                self.facts.push(self.store.same(t, n)?);
            }
            (SortForm::Time, Value::Num(r)) => {
                self.numbers = true;
                self.names.entry((sort, value.clone())).or_insert(t);
                let Some((first, q)) = self.first else {
                    self.first = Some((t, *r));
                    return Ok(());
                };
                let apart = r.checked_sub(q)?.as_int().ok_or(Defect::UNREAD)?;
                self.facts.push(self.store.within(first, t, apart)?);
                let back = apart.checked_neg().ok_or(OutOfRange)?;
                self.facts.push(self.store.within(t, first, back)?);
            }
            _ => {
                if self.written(value, sort).is_none() {
                    self.name_parts(t, value)?;
                }
                let written = self.written(value, sort).ok_or(Defect::UNREAD)?;
                self.numbers |= value.holds(&|part| matches!(part, Value::Num(_)));
                if written != t {
                    self.facts.push(self.store.same(t, written)?);
                }
            }
        }
        Ok(())
    }

    /// Gives each part of `value`, which `t` is, a term that writes it.
    fn name_parts(&mut self, t: TermId, value: &Value) -> Result<(), Unanswered> {
        let sort = self.store.sort(t);
        match (sort.0, value) {
            (SortForm::Any(_), Value::Any(_)) => {
                self.names.insert((sort, value.clone()), t);
                self.apart.push(t);
            }
            (SortForm::Any(_), Value::Data(made)) => {
                let data = self.store.data(sort).ok_or(Defect::UNREAD)?;
                let fields = data.fields_of(made.variant, made.fields.len());
                let fields = fields.ok_or(Defect::UNREAD)?.to_vec();
                for (field, one) in fields.into_iter().zip(&made.fields) {
                    let read = self.store.apply(field, &[t]).map_err(|_| Defect::UNREAD)?;
                    self.name(read, one)?;
                }
            }
            (SortForm::Seq(_), Value::Seq(elements)) => {
                for (nth, one) in elements.iter().enumerate() {
                    let nth = self.store.int(i128::try_from(nth).map_err(|_| OutOfRange)?);
                    let read = self.store.seq_op(SeqOp::At, &[t, nth]);
                    self.name(read.map_err(|_| Defect::UNREAD)?, one)?;
                }
            }
            (SortForm::Set(set), Value::Set(members)) => {
                let of = self.store.member_of(set);
                for one in members {
                    if self.written(one, of).is_none() {
                        let member = self.store.open(of);
                        self.members.push((member, t));
                        self.state(member, one)?;
                    }
                }
            }
            (SortForm::Map(map), Value::Map(pairs)) => {
                let keys = self.store.keys(map, t);
                self.state(keys, &Value::Set(pairs.keys().cloned().collect()))?;
                let (key_sort, _) = self.store.entries_of(map);
                for (key, held) in pairs {
                    let key = self.written(key, key_sort).ok_or(Defect::UNREAD)?;
                    let read = self.store.get_at(map, t, key).map_err(|_| Defect::UNREAD)?;
                    self.state(read, held)?;
                }
                self.names.insert((sort, value.clone()), t);
            }
            _ => return Err(Defect::UNREAD.into()),
        }
        Ok(())
    }

    /// States that `t` is `value` where no term writes it yet.
    fn name(&mut self, t: TermId, value: &Value) -> Result<(), Unanswered> {
        if self.written(value, self.store.sort(t)).is_none() {
            self.state(t, value)?;
        }
        Ok(())
    }

    /// The term that writes `value`, of `sort`, by the names so far.
    fn written(&mut self, value: &Value, sort: Sort) -> Option<TermId> {
        self.store.named_term(value, sort, &self.names)
    }

    /// The facts with each bound member closed: those that read one are one fact,
    /// that the sets have such members.
    fn closed(self) -> Vec<TermId> {
        let store = self.store;
        for _ in &self.members {
            store.close();
        }
        let reads_member = |t: &TermId| store.reads_bound([*t]);
        let (inside, mut facts): (Vec<_>, Vec<_>) = self.facts.into_iter().partition(reads_member);
        if !inside.is_empty() {
            let mut some = store.and(inside);
            for (member, set) in self.members.into_iter().rev() {
                let fails = store.not(some);
                let every = store.every(set, member, fails);
                some = store.not(every);
            }
            facts.push(some);
        }
        facts
    }
}
