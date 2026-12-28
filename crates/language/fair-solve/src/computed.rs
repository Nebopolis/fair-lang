//! Functions the caller computes. A model holds each application of one at
//! the value the caller gives at its arguments' values. Of a full
//! assignment the search compares each such application's row with that
//! value. Where the two differ it states that the arguments at those values
//! give it, an instance of the function's table, and the search runs again.
//! The check computes a stated value again before the search takes it. The
//! rounds one question first states such facts of one function in are
//! bounded, and a question past them ends naming the function.
//!
//! An application with a held definition is compared the same way where
//! the question rests on it, and where the two differ its definition
//! enters.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::answer::{MOST_COMPUTED, Unanswered, Unknown, Unsettled};
use crate::axiom::{Axiom, ComputedFact};
use crate::model::{Row, Valuation};
use crate::store::sort::TermId;
use crate::store::sort::held::FnSym;
use crate::store::term::Store;
use crate::store::value::Value;

/// What computes the value of a function the caller computes, as the
/// engine holds its functions.
pub(crate) trait Computing {
    /// The value `f` gives at `args`, where the caller computes it.
    fn compute(&mut self, f: FnSym, args: &[Value]) -> Option<Value>;

    /// The question is searched again from the start: forget what was met
    /// computing for the search before.
    fn again(&mut self);
}

/// The most answers of the caller held at once.
const MOST_HELD: usize = 4096;

/// The functions the caller computes, through one question.
pub(crate) struct Computed<'c> {
    by: &'c mut dyn Computing,
    /// The rounds each function had facts first stated in.
    rounds: HashMap<FnSym, usize>,
    /// Each application a fact was stated of, at the values it was.
    stated: HashSet<(TermId, Vec<Value>)>,
    /// What the caller answered, since each round asks much of what the last did.
    answers: HashMap<(FnSym, Vec<Value>), Option<Value>>,
}

impl<'c> Computed<'c> {
    pub(crate) fn new(by: &'c mut dyn Computing) -> Computed<'c> {
        Computed {
            by,
            rounds: HashMap::new(),
            stated: HashSet::new(),
            answers: HashMap::new(),
        }
    }

    /// The facts that rule out each application in the tree whose value in
    /// the model differs from what the caller computes at its arguments'
    /// values. A value no term writes out states nothing.
    ///
    /// # Errors
    /// A function had facts first stated in more rounds than one question
    /// may take.
    pub(crate) fn differs<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        rows: Vec<Row>,
        model: &Valuation,
    ) -> Result<Vec<Axiom>, Unknown> {
        let mut out = Vec::new();
        let mut stated: Vec<FnSym> = Vec::new();
        for Row {
            app: t,
            f,
            parts,
            args,
            value,
        } in rows
        {
            let sort = store.sort(t);
            let args: Vec<Value> = (parts.iter().zip(args))
                .map(|(&part, held)| model.whole(store, held, store.sort(part)))
                .collect();
            let given = model.whole(store, value, sort);
            let Some(value) = self.value(f, &args) else {
                continue;
            };
            let written = (parts.iter().zip(&args))
                .all(|(&part, one)| store.writes_value(one, store.sort(part)));
            if value == given || !written || !store.writes_value(&value, sort) {
                continue;
            }
            // A fact stated before still fails where the model holds an
            // argument apart from the value it gives it, which others settle.
            if self.stated.insert((t, args.clone())) && !stated.contains(&f) {
                stated.push(f);
            }
            out.push(Axiom::Computed(ComputedFact {
                app: t,
                f,
                parts,
                args: args.into(),
                value,
            }));
        }
        for f in stated {
            let rounds = self.rounds.entry(f).or_default();
            *rounds += 1;
            if *rounds > MOST_COMPUTED {
                return Err(Unknown::unsettled(Unsettled(f.at)));
            }
        }
        Ok(out)
    }

    /// The value the caller computes of `f` at `args`, each whole, where it
    /// computes one.
    pub(crate) fn value(&mut self, f: FnSym, args: &[Value]) -> Option<Value> {
        let call = (f, args.to_vec());
        if let Some(answer) = self.answers.get(&call) {
            return answer.clone();
        }
        let answer = self.by.compute(f, args);
        if self.answers.len() >= MOST_HELD {
            self.answers.clear();
        }
        self.answers.insert(call, answer.clone());
        answer
    }

    /// What a question ends as that still stated computed values after the
    /// last round it may take: the function stated in the most rounds.
    pub(crate) fn most(&self) -> Unknown {
        let most = self
            .rounds
            .iter()
            .max_by_key(|(f, rounds)| (**rounds, f.at));
        Unknown::unsettled(Unsettled(most.map_or(0, |(f, _)| f.at)))
    }

    /// That each argument of a computed fact keeps the value it states the
    /// function at: what the search tries true first, so a model keeps
    /// its arguments and corrects the value.
    pub(crate) fn kept<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        fact: &Axiom,
    ) -> Result<Vec<TermId>, Unanswered> {
        let Axiom::Computed(ComputedFact { parts, args, .. }) = fact else {
            return Ok(Vec::new());
        };
        Computed::kept_at(store, parts, args)
    }

    /// That each of `parts` keeps the value `args` gives it, where a term
    /// writes it out.
    pub(crate) fn kept_at<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        parts: &[TermId],
        args: &[Value],
    ) -> Result<Vec<TermId>, Unanswered> {
        let mut out = Vec::with_capacity(parts.len());
        for (&part, arg) in parts.iter().zip(args) {
            if let Some(written) = store.value_term(arg, store.sort(part)) {
                out.push(store.same(part, written)?);
            }
        }
        Ok(out)
    }

    /// Whether the caller computes the value a fact of a computed function
    /// states, at the values it states it at. Every other fact checks.
    pub(crate) fn checks(&mut self, fact: &Axiom) -> bool {
        let Axiom::Computed(ComputedFact { f, args, value, .. }) = fact else {
            return true;
        };
        self.by.compute(*f, args).as_ref() == Some(value)
    }
}
