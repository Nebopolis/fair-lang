//! A goal computed at every small value of what it reads: a value that breaks
//! it is an example, and where none does it holds up to that size. It is
//! asked of a goal the solver leaves open, and of one stated to be checked up
//! to a size.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use fair_base::{Cited, CitedText};
use fair_interp::eval::Eval;
use fair_interp::interp::case::{Asked, Cases, Far, OfRuns, Said, Waited};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::session::Trusted;
use fair_lang_base::Rational;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::{Graded as _, StepRef};
use fair_sema::model::value::ModelValue;
use fair_terms::TermRef;

use crate::goal::{Goal, GoalForms, StepGoal};
use crate::profile::SizeProfile;
use crate::prover::{ProverLimits, contract};
use crate::verdict::{Blocker, Concluded, Evidence, Fits, Verdict, Witness};

/// The most cases with no answer before the goal is left as it is.
const UNREAD: usize = 64;

/// The largest size a goal the solver leaves open is computed at.
const LARGEST: usize = 8;

/// The most steps a run takes to the step a goal is asked of, where longer
/// runs are all that is left to ask.
const LONGEST: usize = 64;

/// What the small values say of a goal.
pub(crate) enum Small<'m> {
    /// It breaks at one of them, or they are every value it is asked of.
    Concluded(Concluded<'m>),
    /// It holds at each up to this size.
    UpTo(usize),
    /// They do not answer it.
    Silent(Silence),
}

/// Why the small values of what a goal reads do not answer it.
pub(crate) enum Silence {
    /// It is asked of a run or a step, whose state no small value gives.
    OfRun,
    /// The size it is stated to be checked to has no value.
    NoSize,
    /// None of them up to this size meets what the goal is given.
    NoneMeet(usize),
    /// No run of up to this many steps over values up to this size takes the
    /// step it is asked of, and longer ones may.
    NoRun(usize),
    /// These rules, held before each step, are not all true in any state the
    /// machine starts in, so no run starts.
    NoStart(Vec<CitedText<Cited>>),
    /// It breaks where what a step sends comes again or out of turn, and is
    /// found to break nowhere else.
    OutOfTurn,
    /// What it says comes in the end is found to where what a step sends comes
    /// once and in turn, and the design does not say that it does.
    InTurn,
    /// What it says comes in the end comes only by a step that rests on what
    /// the design does not say.
    Unsaid,
    /// Those of the least size are more than the check computes.
    TooMany,
    /// Too few values are found of this type.
    Few(CitedText<Cited>),
    /// The goal has no answer at some, for this reason where one is known.
    Unread(Option<CitedText<Cited>>),
    /// None of them up to this size settles what it says of every value of
    /// this variable.
    Unsettled(usize, CitedText<Cited>),
    /// One breaks the law it asks, so what else is stated does not imply it.
    Unimplied,
}

impl Silence {
    /// It, as a message says it.
    pub(crate) fn said(&self) -> CitedText<Cited> {
        todo!()
    }
}

/// What the small values of what `goal`, which the solver leaves open,
/// reads say of it.
pub(crate) fn decide<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    limits: ProverLimits,
) -> Small<'m> {
    todo!()
}

/// Whether a run over small values takes `step`, found in as many `steps` of
/// evaluation, so all that says what it does can hold together.
pub(crate) fn is_taken<'m>(step: StepRef<'m>, within: &'m Interpreted, steps: u64) -> bool {
    todo!()
}

/// What is decided of `goal`, stated to be checked at each value up to
/// `size`.
///
/// # Errors
/// Why its values do not answer it.
pub(crate) fn up_to<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    size: usize,
    limits: ProverLimits,
) -> Result<Verdict<'m>, Silence> {
    todo!()
}

/// What the search for results of the calls no body gives says of a rule that
/// states something of them.
pub(crate) enum Tabled<'m> {
    /// Some meet all that is stated of them, this far.
    Fits(Fits<'m>),
    /// None do, with what these state.
    Cannot(Vec<Declared<'m, Any>>),
}

/// How far results of the calls no body gives are found that meet what
/// `goal`, a rule that states something of them, and all else that is stated
/// of them say, up to the size `via upto` states where it states one: none
/// where none are found at the least. The solver left it open for `why`.
pub(crate) fn fits<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    limits: ProverLimits,
    why: &Blocker<'m>,
) -> Option<Tabled<'m>> {
    todo!()
}

/// The rule or the law `goal` asks, which `via upto` may stand on.
pub(crate) fn stated_by<'m>(goal: &Goal<'m>) -> Option<Declared<'m, Any>> {
    todo!()
}

/// The size `via upto` states the rule or the law `goal` asks is checked to,
/// or that it has no value: none where no size is stated.
pub(crate) fn stated_size<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
) -> Option<Result<usize, Silence>> {
    todo!()
}

/// How far a goal is computed at small values.
#[derive(Clone, Copy)]
struct Bounds {
    /// The largest size, one after the other.
    most: usize,
    /// Whether it is then asked of every value, where its types have few.
    every: bool,
    /// The most steps evaluation takes.
    steps: u64,
}

/// What the values of what `goal` reads say of it within `bounds`.
fn asked<'m>(goal: &Goal<'m>, within: &'m Interpreted, bounds: Bounds) -> Small<'m> {
    todo!()
}

/// What runs say of `of`: at each size within `bounds`, those of as many
/// steps, and longer ones where the values of the size are all there are.
fn of_runs<'m>(of: OfRuns<'m>, within: &'m Interpreted, bounds: Bounds) -> Small<'m> {
    todo!()
}

/// What one size said, told to the profile when it is left.
struct Told {
    size: SizeProfile,
    began: Instant,
    /// The steps left, and how many there were.
    left: (Rc<Cell<u64>>, u64),
}

impl Told {
    fn at(size: usize, left: &Rc<Cell<u64>>) -> Told {
        todo!()
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        todo!()
    }
}

/// What the cases of one size say.
enum AtSize<'m> {
    /// This, whatever a larger size says.
    Said(Small<'m>),
    /// It breaks at none of them.
    Unbroken {
        /// Whether it holds at one, and what it is given is not false at each.
        held: bool,
        /// Whether they are runs that start, none of which takes the step it
        /// is asked of.
        untaken: bool,
        /// Whether a larger size has others.
        grows: bool,
        /// Whether those are longer runs alone.
        goes_on: bool,
        /// The size that has every one, where its types have few.
        every_at: Option<usize>,
    },
    /// They have no answer for this, and those of a larger size may.
    Unsettled(Silence),
    /// They are more than the steps left.
    Spent,
}

/// What the cases of `asked` of the size `size` say within the steps `left`,
/// with what `shown` says of the one that breaks it.
fn at_size<'q, 'm>(
    asked: Asked<'q, 'm>,
    within: &'m Interpreted,
    (size, left): (usize, &Rc<Cell<u64>>),
    shown: &impl Fn(&Cases<'q, 'm>) -> Option<Witness<'m>>,
) -> AtSize<'m> {
    todo!()
}

/// What the cases of `asked` say at each size within `bounds` in turn, with
/// what `shown` says of the one that breaks it.
fn at_sizes<'q, 'm>(
    asked: Asked<'q, 'm>,
    within: &'m Interpreted,
    Bounds { most, every, steps }: Bounds,
    shown: impl Fn(&Cases<'q, 'm>) -> Option<Witness<'m>>,
) -> Small<'m> {
    todo!()
}
