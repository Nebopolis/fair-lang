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
    let few = |dice: &mut Dice| 0..dice.roll(3);
    match sort {
        Sort::Truth => Value::Truth(dice.roll(2) == 0),
        Sort::Int => Value::Halves([0, 2, 4, 6, -2][dice.roll(5)]),
        Sort::Ratio => Value::Halves([0, 1, 2, 4, 6, -2, -3][dice.roll(7)]),
        Sort::Text | Sort::Opaque { .. } => Value::Text(TEXTS[dice.roll(HELD)]),
        Sort::List { of } => Value::List(few(dice).map(|_| any(of, dice)).collect()),
        Sort::Set { of } => Value::Set(few(dice).map(|_| any(of, dice)).collect()),
        Sort::Map { key, held } => {
            Value::Map((few(dice).map(|_| (any(key, dice), any(held, dice)))).collect())
        }
        Sort::Data { .. } => {
            let some = dice.roll(3) > 0;
            Value::Maybe(some.then(|| Box::new(any(&Sort::Ratio, dice))))
        }
    }
}

impl<'q> Small<'q> {
    /// Small values of what `question` is of.
    pub(crate) fn of(questions: &'q Questions, question: &Question, dice: &mut Dice) -> Small<'q> {
        let names = question.values.iter();
        // The texts no collection holds are told apart by nothing.
        let mut given = [0; HELD + 1].map(|_| [0, 2, 4, -2][dice.roll(4)]);
        given.rotate_left(1);
        let f =
            std::array::from_fn::<_, { TEXTS.len() }, _>(|nth| (TEXTS[nth], given[nth.min(HELD)]));
        Small {
            questions,
            names: names
                .map(|one| (one.name.clone(), any(&one.sort, dice)))
                .collect(),
            f: f.into(),
        }
    }

    pub(crate) fn holds(&mut self, term: &Term) -> bool {
        match self.value(term) {
            Value::Truth(holds) => holds,
            other => panic!("a truth, not {other:?}"),
        }
    }

    fn halves(&mut self, term: &Term) -> i64 {
        match self.value(term) {
            Value::Halves(halves) => halves,
            other => panic!("a number, not {other:?}"),
        }
    }

    /// The members of a list or a set, in order.
    fn members(&mut self, term: &Term) -> Vec<Value> {
        match self.value(term) {
            Value::List(each) => each,
            Value::Set(each) => each.into_iter().collect(),
            other => panic!("a collection, not {other:?}"),
        }
    }

    fn set(&mut self, term: &Term) -> BTreeSet<Value> {
        self.members(term).into_iter().collect()
    }

    fn value(&mut self, term: &Term) -> Value {
        match term {
            Term::Truth { v } => Value::Truth(*v),
            Term::Num { v } => {
                let (over, under) = v.split_once('/').unwrap_or((v, "1"));
                let part = |written: &str| written.parse::<i64>().expect("a number is written");
                Value::Halves(part(over) * 2 / part(under))
            }
            Term::Text { v } => {
                let text = TEXTS.into_iter().find(|text| text == v);
                Value::Text(text.expect("a text the questions write"))
            }
            Term::Var { name } => {
                let one = self.names.iter().rfind(|(one, _)| one == name);
                one.expect("a name in scope").1.clone()
            }
            Term::Op { op, args } => self.op(op, args),
            Term::Written { sort, args } => {
                let mut each = args.iter().map(|arg| self.value(arg)).collect::<Vec<_>>();
                match sort {
                    Sort::List { .. } => Value::List(each),
                    Sort::Set { .. } => Value::Set(each.into_iter().collect()),
                    _ => {
                        let mut map = BTreeMap::new();
                        while let Some(held) = each.pop() {
                            // The last of the pairs with one key is the one held.
                            map.entry(each.pop().expect("a key")).or_insert(held);
                        }
                        Value::Map(map)
                    }
                }
            }
            Term::Make { args, .. } => {
                let part = args.first().map(|part| Box::new(self.value(part)));
                Value::Maybe(part)
            }
            Term::Is { arm, of } => match self.value(of) {
                Value::Maybe(held) => Value::Truth(held.is_some() == (arm.nth == 1)),
                other => panic!("data, not {other:?}"),
            },
            Term::Choose { cases, .. } => {
                let taken = cases.iter().position(|case| self.holds(&case.when));
                self.value(&cases[taken.expect("a case is taken")].then)
            }
            Term::Call { of, args, .. } => {
                let given = self.value(&args[0]);
                match (of.as_str(), given) {
                    ("f", Value::Text(text)) => Value::Halves(self.f[text]),
                    (_, given) => {
                        let body = self.questions.functions.iter().find(|one| one.name == *of);
                        let body = body.expect("a function of the questions");
                        let names = vec![(body.takes[0].name.clone(), given)];
                        let around = std::mem::replace(&mut self.names, names);
                        let value = self.value(&body.is[0]);
                        self.names = around;
                        value
                    }
                }
            }
            Term::Loop {
                what,
                vars,
                over,
                when,
                then,
                ..
            } => {
                let each = match over {
                    Over::Members { of } => self.members(of),
                    _ => TEXTS.map(Value::Text).to_vec(),
                };
                let mut gives = Vec::new();
                for one in each {
                    self.names.push((vars[0].name.clone(), one));
                    if when.iter().all(|when| self.holds(when)) {
                        gives.push(self.value(&then[0]));
                    }
                    self.names.pop();
                }
                let yes = Value::Truth(true);
                match what {
                    LoopKind::Every => Value::Truth(gives.iter().all(|one| *one == yes)),
                    LoopKind::Some => Value::Truth(gives.contains(&yes)),
                    LoopKind::Count => many(gives.iter().filter(|one| **one == yes).count()),
                    LoopKind::Sum => {
                        let halves = gives.iter().map(|one| match one {
                            Value::Halves(halves) => halves,
                            other => panic!("a number, not {other:?}"),
                        });
                        Value::Halves(halves.sum())
                    }
                    LoopKind::List => Value::List(gives),
                    LoopKind::Set => Value::Set(gives.into_iter().collect()),
                    _ => panic!("a loop the questions do not make"),
                }
            }
            Term::Atom { .. } | Term::Part { .. } | Term::Let { .. } => {
                panic!("a form the questions do not make")
            }
        }
    }

    fn op(&mut self, op: &str, args: &[Term]) -> Value {
        match (op, args) {
            ("not", [a]) => Value::Truth(!self.holds(a)),
            ("and", [a, b]) => Value::Truth(self.holds(a) & self.holds(b)),
            ("or", [a, b]) => Value::Truth(self.holds(a) | self.holds(b)),
            ("implies", [a, b]) => Value::Truth(!self.holds(a) | self.holds(b)),
            ("iff", [a, b]) => Value::Truth(self.holds(a) == self.holds(b)),
            ("eq", [a, b]) => Value::Truth(self.value(a) == self.value(b)),
            ("lt", [a, b]) => Value::Truth(self.halves(a) < self.halves(b)),
            ("le", [a, b]) => Value::Truth(self.halves(a) <= self.halves(b)),
            ("add", [a, b]) => Value::Halves(self.halves(a) + self.halves(b)),
            ("sub", [a, b]) => Value::Halves(self.halves(a) - self.halves(b)),
            ("member", [a, b]) => {
                let member = self.value(a);
                Value::Truth(self.set(b).contains(&member))
            }
            ("subset", [a, b]) => Value::Truth(self.set(a).is_subset(&self.set(b))),
            ("union", [a, b]) => Value::Set(&self.set(a) | &self.set(b)),
            ("inter", [a, b]) => Value::Set(&self.set(a) & &self.set(b)),
            ("without", [a, b]) => Value::Set(&self.set(a) - &self.set(b)),
            ("length", [a]) => many(self.members(a).len()),
            ("concat", [a, b]) => {
                let mut each = self.members(a);
                each.extend(self.members(b));
                Value::List(each)
            }
            ("dedupe", [a]) => {
                let mut once: Vec<Value> = Vec::new();
                for one in self.members(a) {
                    if !once.contains(&one) {
                        once.push(one);
                    }
                }
                Value::List(once)
            }
            ("union_all", [of]) => {
                let each = self.members(of).into_iter().flat_map(|inner| match inner {
                    Value::Set(inner) => inner,
                    other => panic!("a set, not {other:?}"),
                });
                Value::Set(each.collect())
            }
            ("first", [of]) => {
                let first = self.members(of).into_iter().next();
                Value::Maybe(first.map(Box::new))
            }
            ("insert_at", [into, at, put]) => {
                let mut each = self.members(into);
                let at = usize::try_from(self.halves(at) / 2).unwrap_or(0);
                each.insert(at.min(each.len()), self.value(put));
                Value::List(each)
            }
            ("keys" | "values" | "lookup", [map, ..]) => {
                let Value::Map(map) = self.value(map) else {
                    panic!("a map");
                };
                match args.get(1) {
                    None if op == "values" => Value::List(map.into_values().collect()),
                    None => Value::Set(map.into_keys().collect()),
                    Some(key) => {
                        let held = map.get(&self.value(key));
                        Value::Maybe(held.cloned().map(Box::new))
                    }
                }
            }
            _ => panic!("the questions do not ask {op}"),
        }
    }
}

fn many(many: usize) -> Value {
    Value::Halves(i64::try_from(many).expect("a small number") * 2)
}
