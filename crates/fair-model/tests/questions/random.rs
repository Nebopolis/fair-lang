//! Questions made at random, over values of each kind a reading compares: a
//! reader that shows one some values break gives a form a meaning it does not
//! have.

use fair_core::question::{
    Arm, ArmDecl, Asked, Choice, Fact, Family, Function, Goal, LoopKind, Named, Over, Question,
    Questions, Sort, Term,
};

const OPTIONAL: &str = "optional";

/// Numbers that look random and are the same for one start.
pub(crate) struct Dice(pub(crate) u64);

impl Dice {
    /// A number under `sides`.
    pub(crate) fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let sides = u64::try_from(sides).unwrap_or(1).max(1);
        usize::try_from(self.0 % sides).unwrap_or(0)
    }
}

fn boxed(sort: Sort) -> Box<Sort> {
    Box::new(sort)
}

fn set(of: Sort) -> Sort {
    Sort::Set { of: boxed(of) }
}

fn list(of: Sort) -> Sort {
    Sort::List { of: boxed(of) }
}

fn table() -> Sort {
    Sort::Map {
        key: boxed(Sort::Text),
        held: boxed(Sort::Ratio),
    }
}

fn maybe() -> Sort {
    Sort::Data {
        family: OPTIONAL.to_owned(),
        args: vec![Sort::Ratio],
    }
}

fn named(name: &str, sort: Sort) -> Named {
    Named {
        name: name.to_owned(),
        sort,
    }
}

fn op(op: &str, args: Vec<Term>) -> Term {
    Term::Op {
        op: op.to_owned(),
        args,
    }
}

fn arm(nth: u32) -> Arm {
    let name = ["none", "some"][usize::from(nth == 1)].to_owned();
    Arm { nth, name }
}

/// What a term is made of: names in scope, the innermost last.
struct Making {
    dice: Dice,
    names: Vec<Named>,
}

impl Making {
    fn number(&mut self, written: &[&str]) -> Term {
        let v = written[self.dice.roll(written.len())].to_owned();
        Term::Num { v }
    }

    /// A term of `sort` that reads no other.
    fn leaf(&mut self, sort: &Sort) -> Term {
        let of: Vec<&Named> = self.names.iter().filter(|one| one.sort == *sort).collect();
        let nth = self.dice.roll(of.len() + 1);
        // The innermost of one name hides the rest.
        let seen = of.get(nth).filter(|one| {
            let last = self.names.iter().rfind(|other| other.name == one.name);
            last.is_some_and(|last| last.sort == *sort)
        });
        if let Some(one) = seen {
            return Term::Var {
                name: one.name.clone(),
            };
        }
        match sort {
            Sort::Truth => {
                let of = &[Sort::Int, Sort::Ratio, Sort::Text][self.dice.roll(3)];
                self.of_two(&["eq"], of, 0)
            }
            Sort::Int => self.number(&["0", "1", "2", "-1"]),
            Sort::Ratio => self.number(&["0", "1", "1/2", "-3/2"]),
            Sort::Data { .. } => Term::Make {
                arm: arm(0),
                sort: sort.clone(),
                args: Vec::new(),
            },
            Sort::List { .. } | Sort::Set { .. } | Sort::Map { .. } => Term::Written {
                sort: sort.clone(),
                args: Vec::new(),
            },
            Sort::Text | Sort::Opaque { .. } => Term::Text {
                v: ["", "a"][self.dice.roll(2)].to_owned(),
            },
        }
    }

    /// One of the operations `ops`, of two terms of the sort `of`.
    fn of_two(&mut self, ops: &[&str], of: &Sort, deep: usize) -> Term {
        let name = ops[self.dice.roll(ops.len())];
        op(name, vec![self.term(of, deep), self.term(of, deep)])
    }

    /// A term of `sort` at most `deep` terms deep.
    fn term(&mut self, sort: &Sort, deep: usize) -> Term {
        if deep == 0 || self.dice.roll(5) == 0 {
            return self.leaf(sort);
        }
        let deep = deep - 1;
        if *sort != Sort::Truth && self.dice.roll(6) == 0 {
            return self.choice(sort, deep);
        }
        match sort {
            Sort::Truth => self.truth(deep),
            Sort::Int => match self.dice.roll(6) {
                0 => self.of_two(&["add", "sub"], sort, deep),
                1 | 2 => {
                    let of = &collections()[self.dice.roll(6)];
                    op("length", vec![self.term(of, deep)])
                }
                3 => self.over(LoopKind::Count, &Sort::Text, &Sort::Truth, deep),
                4 => self.over(LoopKind::Sum, &Sort::Int, &Sort::Int, deep),
                _ => Term::Call {
                    of: "f".to_owned(),
                    sorts: Vec::new(),
                    args: vec![self.term(&Sort::Text, deep)],
                },
            },
            // A whole number stands for a ratio too.
            Sort::Ratio => match self.dice.roll(3) {
                0 => self.of_two(&["add", "sub"], sort, deep),
                1 => self.term(&Sort::Int, deep),
                _ => self.leaf(sort),
            },
            Sort::Data { .. } => match self.dice.roll(4) {
                0 => Term::Make {
                    arm: arm(1),
                    sort: sort.clone(),
                    args: vec![self.term(&Sort::Ratio, deep)],
                },
                1 => Term::Call {
                    of: "h".to_owned(),
                    sorts: Vec::new(),
                    args: vec![self.term(&Sort::Ratio, deep)],
                },
                2 => op("first", vec![self.term(&list(Sort::Ratio), deep)]),
                _ => {
                    let map = self.term(&table(), deep);
                    op("lookup", vec![map, self.term(&Sort::Text, deep)])
                }
            },
            Sort::Set { of } => match (self.dice.roll(5), &**of) {
                (0 | 1, _) => self.of_two(&["union", "inter", "without"], sort, deep),
                (2, Sort::Text) => op("keys", vec![self.term(&table(), deep)]),
                (3, Sort::Text) => op("union_all", vec![self.term(&set(set(Sort::Text)), deep)]),
                (2, Sort::Ratio) => self.whole(LoopKind::Set, &set(Sort::Int), deep),
                (3, Sort::Set { .. }) => self.over(LoopKind::Set, &Sort::Text, of, deep),
                (3, _) => self.over(LoopKind::Set, of, of, deep),
                _ => self.written(sort, &[(**of).clone()], deep),
            },
            Sort::List { of } => match (self.dice.roll(6), &**of) {
                (0, _) => self.of_two(&["concat"], sort, deep),
                (1, _) => op("dedupe", vec![self.term(sort, deep)]),
                (2, Sort::Ratio) => self.whole(LoopKind::List, sort, deep),
                (2, _) => self.over(LoopKind::List, &Sort::Text, of, deep),
                (3, Sort::Ratio) => op("values", vec![self.term(&table(), deep)]),
                (4, _) => {
                    let into = vec![self.term(sort, deep), self.leaf(&Sort::Int)];
                    let put = self.term(of, deep);
                    op("insert_at", into.into_iter().chain([put]).collect())
                }
                _ => self.written(sort, &[(**of).clone()], deep),
            },
            Sort::Map { .. } => self.written(sort, &[Sort::Text, Sort::Ratio], deep),
            Sort::Text | Sort::Opaque { .. } => self.leaf(sort),
        }
    }

    /// A collection of whole numbers that stands for one of ratios: each is
    /// given as it is.
    fn whole(&mut self, what: LoopKind, sort: &Sort, deep: usize) -> Term {
        let of = match sort {
            Sort::List { .. } => list(Sort::Int),
            _ => sort.clone(),
        };
        let name = Term::Var {
            name: "n".to_owned(),
        };
        Term::Loop {
            what,
            vars: vec![named("n", Sort::Int)],
            over: Over::Members {
                of: Box::new(self.term(&of, deep)),
            },
            when: Vec::new(),
            then: vec![name],
            down: Vec::new(),
        }
    }

    fn written(&mut self, sort: &Sort, of: &[Sort], deep: usize) -> Term {
        let many = self.dice.roll(3);
        let each = (0..many).flat_map(|_| of).collect::<Vec<&Sort>>();
        Term::Written {
            sort: sort.clone(),
            args: each.into_iter().map(|of| self.term(of, deep)).collect(),
        }
    }

    fn choice(&mut self, sort: &Sort, deep: usize) -> Term {
        let first = Choice {
            when: self.term(&Sort::Truth, deep),
            then: self.term(sort, deep),
        };
        let other = Choice {
            when: Term::Truth { v: true },
            then: self.term(sort, deep),
        };
        Term::Choose {
            cases: vec![first, other],
            covers: true,
        }
    }

    /// A loop over the members of a set of values of the sort `of`, or over
    /// every text where it says a thing of each.
    fn over(&mut self, what: LoopKind, of: &Sort, gives: &Sort, deep: usize) -> Term {
        // A name it binds may be one of those around it.
        let name = match of {
            Sort::Text => ["t1", "x", "y"],
            Sort::Int => ["i1", "j", "k"],
            Sort::Ratio => ["q1", "r", "p"],
            _ => ["s1", "g", "o"],
        }[self.dice.roll(3)];
        let is_claim = matches!(what, LoopKind::Every | LoopKind::Some);
        let over = if is_claim && *of == Sort::Text && self.dice.roll(3) == 0 {
            Over::Values {
                value: named(name, Sort::Text),
                holds: Box::new(Term::Truth { v: true }),
            }
        } else {
            Over::Members {
                of: Box::new(self.term(&set(of.clone()), deep)),
            }
        };
        self.names.push(named(name, of.clone()));
        let when = match self.dice.roll(2) {
            0 => vec![self.term(&Sort::Truth, deep)],
            _ => Vec::new(),
        };
        let then = vec![self.term(gives, deep)];
        self.names.pop();
        Term::Loop {
            what,
            vars: vec![named(name, of.clone())],
            over,
            when,
            then,
            down: Vec::new(),
        }
    }

    fn truth(&mut self, deep: usize) -> Term {
        match self.dice.roll(12) {
            0 | 1 => self.of_two(&["and", "or"], &Sort::Truth, deep),
            2 => self.of_two(&["implies", "iff"], &Sort::Truth, deep),
            3 => op("not", vec![self.term(&Sort::Truth, deep)]),
            4 | 5 => {
                let plain = [Sort::Int, Sort::Ratio, Sort::Text, table(), maybe()];
                let nth = self.dice.roll(11);
                let of = plain.get(nth).cloned();
                let of = of.unwrap_or_else(|| collections()[nth - 5].clone());
                self.of_two(&["eq"], &of, deep)
            }
            6 => self.of_two(&["lt", "le"], &Sort::Int, deep),
            7 => self.of_two(&["lt", "le"], &Sort::Ratio, deep),
            8 => {
                let of = [Sort::Text, Sort::Ratio, set(Sort::Text)][self.dice.roll(3)].clone();
                let member = self.term(&of, deep);
                op("member", vec![member, self.term(&set(of), deep)])
            }
            9 => {
                let of = [Sort::Text, Sort::Ratio][self.dice.roll(2)].clone();
                self.of_two(&["subset"], &set(of), deep)
            }
            10 => Term::Is {
                arm: arm(1),
                of: Box::new(self.term(&maybe(), deep)),
            },
            _ => {
                let what = [LoopKind::Every, LoopKind::Some][self.dice.roll(2)];
                let of = [Sort::Text, Sort::Text, Sort::Ratio, set(Sort::Text)];
                let of = of[self.dice.roll(4)].clone();
                self.over(what, &of, &Sort::Truth, deep)
            }
        }
    }
}

fn collections() -> [Sort; 6] {
    [
        set(Sort::Text),
        set(Sort::Ratio),
        set(Sort::Int),
        set(set(Sort::Text)),
        list(Sort::Int),
        list(Sort::Ratio),
    ]
}

/// The names a claim is about.
fn values() -> Vec<Named> {
    vec![
        named("i1", Sort::Int),
        named("i2", Sort::Int),
        named("q1", Sort::Ratio),
        named("q2", Sort::Ratio),
        named("t1", Sort::Text),
        named("t2", Sort::Text),
        named("c1", Sort::Truth),
        named("c2", Sort::Truth),
        named("s1", set(Sort::Text)),
        named("s2", set(Sort::Text)),
        named("l1", list(Sort::Int)),
        named("n1", set(Sort::Int)),
        named("r1", set(Sort::Ratio)),
        named("g1", set(set(Sort::Text))),
        named("l2", list(Sort::Ratio)),
        named("m1", table()),
        named("m2", table()),
        named("o1", maybe()),
    ]
}

/// The family of a value that may be absent.
fn optional() -> Family {
    let arms = vec![
        ArmDecl {
            name: "none".to_owned(),
            parts: Vec::new(),
        },
        ArmDecl {
            name: "some".to_owned(),
            parts: vec![named(
                "value",
                Sort::Opaque {
                    name: "parameter 0".to_owned(),
                },
            )],
        },
    ];
    Family {
        name: OPTIONAL.to_owned(),
        of: 1,
        arms,
    }
}

/// `many` questions made from `start`, each a goal of its own by its place.
pub(crate) fn questions(start: u64, many: usize) -> Questions {
    let values = values();
    let mut making = Making {
        dice: Dice(start.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        names: vec![named("n1", Sort::Ratio)],
    };
    let functions = vec![
        Function {
            name: "f".to_owned(),
            sorts: Vec::new(),
            takes: vec![named("n1", Sort::Text)],
            gives: Sort::Int,
            is: Vec::new(),
        },
        Function {
            name: "h".to_owned(),
            sorts: Vec::new(),
            takes: vec![named("n1", Sort::Ratio)],
            gives: maybe(),
            is: vec![Term::Make {
                arm: arm(1),
                sort: maybe(),
                args: vec![making.choice(&Sort::Ratio, 1)],
            }],
        },
    ];
    making.names.clone_from(&values);
    let goals = (0..many).map(|nth| {
        let given = (0..making.dice.roll(3)).map(|_| Fact {
            from: "given".to_owned(),
            footing: "stated".to_owned(),
            of_call: false,
            sorts: Vec::new(),
            holds: making.truth(1),
        });
        let given = given.collect();
        let question = Question {
            part: "goal".to_owned(),
            asks: "always".to_owned(),
            values: values.clone(),
            functions: Vec::new(),
            given,
            shares: Vec::new(),
            claim: making.truth(3),
            notes: Vec::new(),
            lacks: Vec::new(),
        };
        Goal {
            about: format!("{start}.{nth}"),
            at: "random".to_owned(),
            form: "holds".to_owned(),
            step: Vec::new(),
            verdict: vec!["holds".to_owned()],
            asked: Asked::Questions {
                each: vec![question],
            },
        }
    });
    let goals = goals.collect();
    Questions {
        families: vec![optional()],
        functions,
        facts: Vec::new(),
        clashes: Vec::new(),
        machines: Vec::new(),
        goals,
    }
}
