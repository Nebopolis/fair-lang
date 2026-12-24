//! The data of a design's questions: what each goal asks, with all it is
//! given, in one small set of term forms. A reader outside the checker gives
//! the forms their meaning once and can then prove or refute any goal of any
//! design. A part that may be absent is a list of none or one, so a reader
//! needs no null.

use serde::Serialize;

/// Every question of one design, with what they read.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct Questions {
    /// The families of data their values are of.
    pub families: Vec<Family>,
    /// The functions they call, but for those a question has of its own.
    pub functions: Vec<Function>,
    /// The facts that read no question's values, which each question given
    /// one names.
    pub facts: Vec<Shared>,
    /// The functions and shared facts two questions read as two, which no
    /// reader may take for one: none where the writer is sound.
    pub clashes: Vec<String>,
    /// The machines whose states' reach a goal asks about.
    pub machines: Vec<Machine>,
    /// The goals, in the order the checks ask them.
    pub goals: Vec<Goal>,
}

/// One goal of the design.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Goal {
    /// What it is about: the path of a declaration, or where its line is.
    pub about: String,
    /// The file and the line it is about.
    pub at: String,
    /// The word of its form.
    pub form: String,
    /// The step it is asked across, none or one.
    pub step: Vec<String>,
    /// What the checker decides of it, `holds`, `breaks`, `undecided`,
    /// `faulted` or, where an error keeps it from being asked, `not asked`:
    /// none where its verdicts were not asked for.
    pub verdict: Vec<String>,
    /// How it is asked.
    pub asked: Asked,
}

/// How a goal is asked.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Asked {
    /// It holds where every one of these does.
    Questions {
        /// The questions.
        each: Vec<Question>,
    },
    /// Evaluating the design alone decides it.
    Computed,
    /// The initial state of the machine reaches the state.
    Reached {
        /// The machine.
        machine: String,
        /// The state.
        state: String,
    },
    /// A case of the machine leaves the state wherever the initial state
    /// reaches it.
    Left {
        /// The machine.
        machine: String,
        /// The state.
        state: String,
    },
    /// It asks about the runs of the design's machines.
    Runs,
    /// It is not written, for this reason.
    Gap {
        /// Why.
        why: String,
    },
}

/// One question, closed but for the values it is of.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Question {
    /// Which of its goal's or machine's questions it is, or `calls`, where it
    /// is of what calls are known to give.
    pub part: String,
    /// What it asks: `always`, `sometimes`, `kept`, `takes`, `stated` or
    /// `condition`.
    pub asks: String,
    /// The values it is of, each any value of its sort.
    pub values: Vec<Named>,
    /// The functions it is of, each any function of its sorts: what its step
    /// calls and is given, and values nothing states inside a loop.
    pub functions: Vec<Function>,
    /// What it is given of them.
    pub given: Vec<Fact>,
    /// The names of the shared facts it is given.
    pub shares: Vec<String>,
    /// The claim it asks about.
    pub claim: Term,
    /// What a reader of an answer is to know: a place no rule of the step
    /// states.
    pub notes: Vec<String>,
    /// What it is not given that the design says, as it has no meaning: with
    /// any, values that fail the claim may be none the design allows.
    pub lacks: Vec<String>,
}

/// A fact a question is given.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Fact {
    /// Where it comes from.
    pub from: String,
    /// `stated`, `defines` or `owed`: whether a proof may take it as it is,
    /// takes it as what a function or a value is, or is to show it.
    pub footing: String,
    /// Whether it is a rule of a call the step makes.
    pub of_call: bool,
    /// The sorts it is of: it holds at every sort each stands for.
    pub sorts: Vec<String>,
    /// What holds.
    pub holds: Term,
}

/// A fact that is the same in every question.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Shared {
    /// Its name.
    pub name: String,
    /// The fact.
    pub fact: Fact,
}

/// A name with the sort of what it stands for.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Named {
    /// The name.
    pub name: String,
    /// The sort.
    pub sort: Sort,
}

/// A function: for any arguments of the sorts it takes, its value is one of
/// the sort it gives, and its body's where it has one.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Function {
    /// Its name.
    pub name: String,
    /// The sorts it is of, each any sort.
    pub sorts: Vec<String>,
    /// What it takes.
    pub takes: Vec<Named>,
    /// The sort of its value.
    pub gives: Sort,
    /// Its body, none where only the facts it is read in say what it gives.
    pub is: Vec<Term>,
}

/// A machine, as the reach of its states follows it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Machine {
    /// Its path.
    pub name: String,
    /// The states it starts in.
    pub initial: Vec<AtState>,
    /// Its cases.
    pub cases: Vec<Case>,
    /// Why its cases cannot be followed, where they cannot.
    pub gap: Vec<String>,
}

/// One case of a machine. It leads nowhere where the machine stays or
/// refuses.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Case {
    /// The states it leaves.
    pub from: Vec<AtState>,
    /// The states it leads to.
    pub to: Vec<AtState>,
    /// Whether it leads out of the machine.
    pub exits: bool,
    /// Whether its guard can hold, none where it has no guard.
    pub guard: Vec<Question>,
}

/// A state a machine's line names.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AtState {
    /// The state.
    pub state: String,
    /// Where a const of the design chooses among the states named there, the
    /// condition that it takes this one.
    pub chosen: Vec<Question>,
}

/// A family of data: its arms, over the sorts it is of.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Family {
    /// Its name.
    pub name: String,
    /// How many sorts it is of, which `parameter 0` and on name in its parts.
    pub of: usize,
    /// Its arms, in the order of their values.
    pub arms: Vec<ArmDecl>,
}

/// An arm of a family.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ArmDecl {
    /// Its name.
    pub name: String,
    /// Its parts, in order.
    pub parts: Vec<Named>,
}

/// A sort of values.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Sort {
    /// Truths.
    Truth,
    /// Whole numbers.
    Int,
    /// Exact ratios.
    Ratio,
    /// Texts.
    Text,
    /// Lists.
    List {
        /// The sort of an element.
        of: Box<Sort>,
    },
    /// Sets.
    Set {
        /// The sort of a member.
        of: Box<Sort>,
    },
    /// Maps.
    Map {
        /// The sort of a key.
        key: Box<Sort>,
        /// The sort of what a key holds.
        held: Box<Sort>,
    },
    /// The values of a family at these sorts.
    Data {
        /// The family.
        family: String,
        /// The sorts.
        args: Vec<Sort>,
    },
    /// Values known only by identity.
    Opaque {
        /// The name of the sort.
        name: String,
    },
}

/// An arm a term makes, tests or reads a part of.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Arm {
    /// Its place in its family, which orders values.
    pub nth: u32,
    /// Its name.
    pub name: String,
}

/// What a loop makes of its members.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopKind {
    /// Whether the body holds of every tuple of members.
    Every,
    /// Whether it holds of some tuple.
    Some,
    /// How many tuples it holds of, by place where the members are a list's.
    Count,
    /// The sum of what it gives of each member taken.
    Sum,
    /// The list of what it gives, in the order of the members.
    List,
    /// The set of what it gives.
    Set,
    /// The least value it gives.
    Least,
    /// The greatest value it gives.
    Greatest,
    /// The member first by its keys.
    First,
    /// The member last by its keys.
    Last,
}

/// What a loop ranges over.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Over {
    /// The members of a set, or the elements of a list, place by place.
    Members {
        /// The collection.
        of: Box<Term>,
    },
    /// The values of a sort for which a condition holds.
    Values {
        /// The name the condition reads the value by, with its sort.
        value: Named,
        /// The condition.
        holds: Box<Term>,
    },
    /// The whole numbers from one to another.
    Range {
        /// The least.
        low: Box<Term>,
        /// The greatest.
        high: Box<Term>,
    },
}

/// One case of a choice.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Choice {
    /// Where it is taken.
    pub when: Term,
    /// Its value.
    pub then: Term,
}

/// A term.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Term {
    /// `true` or `false`.
    Truth {
        /// Which.
        v: bool,
    },
    /// A number, written `n` or `n/d`.
    Num {
        /// The number.
        v: String,
    },
    /// A text.
    Text {
        /// The text.
        v: String,
    },
    /// A value known only by identity: two are one where they are of one
    /// sort and one name.
    Atom {
        /// Its sort.
        of: String,
        /// Its name.
        id: String,
    },
    /// What a name stands for.
    Var {
        /// The name.
        name: String,
    },
    /// A closed operation.
    Op {
        /// The operation.
        op: String,
        /// Its operands.
        args: Vec<Term>,
    },
    /// A list, a set or a map written out.
    Written {
        /// Its sort, which says which of them it is.
        sort: Sort,
        /// Its members, or each key of a map with what it holds after it.
        args: Vec<Term>,
    },
    /// The value of an arm made of these parts.
    Make {
        /// The arm.
        arm: Arm,
        /// The sort of the value.
        sort: Sort,
        /// The parts.
        args: Vec<Term>,
    },
    /// A part of a value of an arm.
    Part {
        /// The arm.
        arm: Arm,
        /// The part's place in the arm.
        nth: usize,
        /// The part's name.
        name: String,
        /// The value.
        of: Box<Term>,
    },
    /// Whether a value is of an arm.
    Is {
        /// The arm.
        arm: Arm,
        /// The value.
        of: Box<Term>,
    },
    /// The value of the first case taken.
    Choose {
        /// The cases.
        cases: Vec<Choice>,
        /// Whether some case is always taken.
        covers: bool,
    },
    /// A call of a function.
    Call {
        /// Its name.
        of: String,
        /// The sorts it is called at, where it is of any.
        sorts: Vec<Sort>,
        /// Its arguments.
        args: Vec<Term>,
    },
    /// A loop.
    Loop {
        /// What it makes.
        what: LoopKind,
        /// The name of each member of a tuple.
        vars: Vec<Named>,
        /// What each ranges over.
        over: Over,
        /// The condition a member is taken under, none or one.
        when: Vec<Term>,
        /// What is read of a tuple: one term, or the keys of a member.
        then: Vec<Term>,
        /// For each key, whether the greatest is first.
        down: Vec<bool>,
    },
    /// A term with a name for a value it reads more than once.
    Let {
        /// The name.
        name: String,
        /// The value.
        value: Box<Term>,
        /// The term.
        then: Box<Term>,
    },
}

impl Term {
    /// The terms right inside it.
    #[must_use]
    pub fn inside(&self) -> Vec<&Term> {
        match self {
            Term::Truth { .. }
            | Term::Num { .. }
            | Term::Text { .. }
            | Term::Atom { .. }
            | Term::Var { .. } => Vec::new(),
            Term::Op { args, .. }
            | Term::Written { args, .. }
            | Term::Make { args, .. }
            | Term::Call { args, .. } => args.iter().collect(),
            Term::Part { of, .. } | Term::Is { of, .. } => vec![of],
            Term::Choose { cases, .. } => (cases.iter())
                .flat_map(|case| [&case.when, &case.then])
                .collect(),
            Term::Loop {
                over, when, then, ..
            } => {
                let over: Vec<&Term> = match over {
                    Over::Members { of } => vec![of],
                    Over::Values { holds, .. } => vec![holds],
                    Over::Range { low, high } => vec![low, high],
                };
                over.into_iter().chain(when).chain(then).collect()
            }
            Term::Let { value, then, .. } => vec![value, then],
        }
    }

    /// How many terms deep it is, which a reader goes down by a call each.
    pub(crate) fn deep(&self) -> usize {
        let mut deepest = 0;
        let mut todo = vec![(self, 1)];
        while let Some((term, deep)) = todo.pop() {
            deepest = deepest.max(deep);
            todo.extend(term.inside().into_iter().map(|inner| (inner, deep + 1)));
        }
        deepest
    }
}
