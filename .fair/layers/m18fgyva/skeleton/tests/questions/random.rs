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
        todo!()
    }
}

fn boxed(sort: Sort) -> Box<Sort> {
    todo!()
}

fn set(of: Sort) -> Sort {
    todo!()
}

fn list(of: Sort) -> Sort {
    todo!()
}

fn table() -> Sort {
    todo!()
}

fn maybe() -> Sort {
    todo!()
}

fn named(name: &str, sort: Sort) -> Named {
    todo!()
}

fn op(op: &str, args: Vec<Term>) -> Term {
    todo!()
}

fn arm(nth: u32) -> Arm {
    todo!()
}

/// What a term is made of: names in scope, the innermost last.
struct Making {
    dice: Dice,
    names: Vec<Named>,
}

impl Making {
    fn number(&mut self, written: &[&str]) -> Term {
        todo!()
    }

    /// A term of `sort` that reads no other.
    fn leaf(&mut self, sort: &Sort) -> Term {
        todo!()
    }

    /// One of the operations `ops`, of two terms of the sort `of`.
    fn of_two(&mut self, ops: &[&str], of: &Sort, deep: usize) -> Term {
        todo!()
    }

    /// A term of `sort` at most `deep` terms deep.
    fn term(&mut self, sort: &Sort, deep: usize) -> Term {
        todo!()
    }

    /// A collection of whole numbers that stands for one of ratios: each is
    /// given as it is.
    fn whole(&mut self, what: LoopKind, sort: &Sort, deep: usize) -> Term {
        todo!()
    }

    fn written(&mut self, sort: &Sort, of: &[Sort], deep: usize) -> Term {
        todo!()
    }

    fn choice(&mut self, sort: &Sort, deep: usize) -> Term {
        todo!()
    }

    /// A loop over the members of a set of values of the sort `of`, or over
    /// every text where it says a thing of each.
    fn over(&mut self, what: LoopKind, of: &Sort, gives: &Sort, deep: usize) -> Term {
        todo!()
    }

    fn truth(&mut self, deep: usize) -> Term {
        todo!()
    }
}

fn collections() -> [Sort; 6] {
    todo!()
}

/// The names a claim is about.
fn values() -> Vec<Named> {
    todo!()
}

/// The family of a value that may be absent.
fn optional() -> Family {
    todo!()
}

/// `many` questions made from `start`, each a goal of its own by its place.
pub(crate) fn questions(start: u64, many: usize) -> Questions {
    todo!()
}
