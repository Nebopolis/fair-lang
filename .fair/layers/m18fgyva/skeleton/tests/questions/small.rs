//! What the terms of a random question are at small values, computed straight
//! from what each form means.

use std::collections::{BTreeMap, BTreeSet};

use fair_core::question::{LoopKind, Over, Question, Questions, Sort, Term};

use crate::random::Dice;

/// The texts there are: those the questions write, two more, and those no
/// collection holds, which stand for every other text: as many as claims of
/// every text lie in one another.
const TEXTS: [&str; 7] = ["", "a", "b", "c", "any other", "another", "a third"];
const HELD: usize = 4;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Value {
    Truth(bool),
    /// A number, by how many halves it is.
    Halves(i64),
    Text(&'static str),
    List(Vec<Value>),
    Set(BTreeSet<Value>),
    Map(BTreeMap<Value, Value>),
    Maybe(Option<Box<Value>>),
}

/// What each name stands for, the innermost last, and what `f` gives.
#[derive(Debug)]
pub(crate) struct Small<'q> {
    questions: &'q Questions,
    names: Vec<(String, Value)>,
    f: BTreeMap<&'static str, i64>,
}

fn any(sort: &Sort, dice: &mut Dice) -> Value {
    todo!()
}

impl<'q> Small<'q> {
    /// Small values of what `question` is of.
    pub(crate) fn of(questions: &'q Questions, question: &Question, dice: &mut Dice) -> Small<'q> {
        todo!()
    }

    pub(crate) fn holds(&mut self, term: &Term) -> bool {
        todo!()
    }

    fn halves(&mut self, term: &Term) -> i64 {
        todo!()
    }

    /// The members of a list or a set, in order.
    fn members(&mut self, term: &Term) -> Vec<Value> {
        todo!()
    }

    fn set(&mut self, term: &Term) -> BTreeSet<Value> {
        todo!()
    }

    fn value(&mut self, term: &Term) -> Value {
        todo!()
    }

    fn op(&mut self, op: &str, args: &[Term]) -> Value {
        todo!()
    }
}

fn many(many: usize) -> Value {
    todo!()
}
