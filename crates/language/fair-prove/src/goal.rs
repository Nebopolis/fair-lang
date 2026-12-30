//! Goals: what a check asks the prover to show. The goals are one closed
//! enum of forms that name machines, steps, rules and places, never an
//! encoding, so a check writes them and the prover alone decides them.

use std::sync::Arc;

use fair_base::{Cited, CitedText};
use fair_interp::interp::session::Trusted;
use fair_interp::interp::trial::Trial;
use fair_interp::limit::Limit;
use fair_interp::range::RangeAt;
use fair_lang_base::Reported;
use fair_sema::model::Modelled;
use fair_sema::model::count::{CountedCall, Unended};
use fair_sema::model::declared::{Any, Declared, ObligationRef, Promised, Under, kind};
use fair_sema::model::handles::Graded as _;
use fair_sema::model::handles::{
    DefinitionRefinement, HeldRule, MachineRef, MemberRule, Overlap, Pair, Refinement, State,
    StepRef,
};
use fair_sema::model::lines::Narrowing;
use fair_sema::model::start::Start;

use crate::lower::NoTerm;

mod goals;
mod reach_asked;
mod step_asked;

pub use goals::Goal;
pub(crate) use goals::GoalForms;
pub(crate) use reach_asked::{ReachAsked, ReachGoal, ReachKind};
pub(crate) use step_asked::StepGoal;

/// A value against one refinement its place asks: an obligation the
/// elaborator recorded in a body, with the facts in force there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Meets<'m> {
    /// The obligation.
    pub obligation: ObligationRef<'m>,
}

/// What holds of a function or a provider's definition for every input it
/// takes: a rule under it, its own body where the function is a law, or a
/// rule on the op the definition defines. The facts in force are what the
/// types of its parameters ask, or of the value that answers and its input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ForInputs<'m>(pub(crate) Claimed<'m>);

/// What a goal over a function's inputs asks of them, each case the one
/// handle its trial is built from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Claimed<'m> {
    /// A rule under the function or the definition.
    Rule(Under<'m>),
    /// A rule on the op a definition defines, which reads `this` and
    /// `input`.
    OnOp(Promised<'m>),
    /// A law of the design, whose body is true of every input.
    Law(Declared<'m, kind::Fn>),
}

impl<'m> From<Under<'m>> for ForInputs<'m> {
    fn from(under: Under<'m>) -> ForInputs<'m> {
        ForInputs(Claimed::Rule(under))
    }
}

impl<'m> From<Promised<'m>> for ForInputs<'m> {
    fn from(promised: Promised<'m>) -> ForInputs<'m> {
        ForInputs(Claimed::OnOp(promised))
    }
}

impl<'m> ForInputs<'m> {
    /// That the law `law` states is true of every input.
    #[must_use]
    pub const fn of_law(law: Declared<'m, kind::Fn>) -> ForInputs<'m> {
        ForInputs(Claimed::Law(law))
    }

    /// The law of the design it asks hold for every input, none for a rule.
    pub(crate) const fn law(&self) -> Option<Declared<'m, kind::Fn>> {
        match self.0 {
            Claimed::Law(law) => Some(law),
            Claimed::Rule(_) | Claimed::OnOp(_) => None,
        }
    }

    /// The rule on an op it asks of a provider's definition, none for a
    /// rule under a function or a law.
    pub(crate) const fn promised(&self) -> Option<Promised<'m>> {
        match self.0 {
            Claimed::OnOp(promised) => Some(promised),
            Claimed::Rule(_) | Claimed::Law(_) => None,
        }
    }

    /// Whether it is asked across a call of a writing definition, as a step
    /// of its op, rather than for the inputs of a function.
    pub(crate) fn across(&self) -> bool {
        self.promised()
            .is_some_and(|promised| promised.stepped().is_some())
    }

    /// The rule or the law that states what it asks.
    pub(crate) fn stated_by(&self) -> Declared<'m, Any> {
        match self.0 {
            Claimed::Rule(under) => under.rule().any(),
            Claimed::OnOp(promised) => promised.rule().any(),
            Claimed::Law(law) => law.any(),
        }
    }

    /// The function or the definition whose inputs it is asked for.
    pub(crate) fn function(&self) -> Declared<'m, kind::CallableDecl> {
        match self.0 {
            Claimed::Rule(under) => under.function(),
            Claimed::OnOp(promised) => promised.definition(),
            Claimed::Law(law) => Declared::<kind::CallableDecl>::from(law),
        }
    }

    /// The trial of the function's inputs that it asks.
    ///
    /// # Errors
    /// Why the function or its rule has no trial.
    pub(crate) fn trial(&self) -> Result<Trial<'m>, NoTerm<'m>> {
        let trial = match self.0 {
            Claimed::Rule(under) => Trial::of_under(under),
            Claimed::OnOp(promised) => Trial::of_promised(promised),
            Claimed::Law(law) => Trial::of_law(law),
        };
        trial.map_err(NoTerm::from)
    }

    /// The laws it rests on: a law of the design, and a rule another goal names, rest
    /// on std's and what the design assumes, never on what they show. One that rests
    /// on what an interface promises shows no promise.
    pub(crate) fn trusted(&self) -> Trusted {
        let rests_on_a_promise = match self.0 {
            Claimed::Law(law) => law.rests_on_a_promise(),
            Claimed::Rule(under) if under.rule().is_a_reason() => under.rule().rests_on_a_promise(),
            Claimed::Rule(_) | Claimed::OnOp(_) => return Trusted::All,
        };
        if rests_on_a_promise {
            Trusted::Interfaces
        } else {
            Trusted::Std
        }
    }

    /// Whether it asks a definition for a rule on its op that reads an op of an
    /// interface, which the promise of that op may not show.
    pub(crate) fn mentions_an_interface(&self) -> bool {
        (self.promised()).is_some_and(|promised| promised.rule().reads_an_interface())
    }
}

/// A field's value in an attribute against its value in the one the
/// attribute's node inherits, which it must equal or, where it is a set, be
/// a subset of. No fact is in force beyond the two values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Narrows<'m> {
    /// The field written, with the value written and the value inherited.
    pub narrowing: Narrowing<'m>,
}

/// An attribute type: what its `via attr` says of it computes, so the
/// attributes of it are in effect where they stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Describes<'m> {
    /// The attribute type.
    pub record: Declared<'m, kind::Record>,
}

/// Two steps of a machine that take one pair: on no pair both take can
/// what each must hold for hold at once. The facts in force are what the
/// types of the instance's fields and of the event's payload ask.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Disjoint<'m> {
    /// The two steps and the pairs both take.
    pub overlap: Overlap<'m>,
}

/// A state and an event that only guarded steps take, and that no
/// `otherwise` answers: one of the steps that take the pair is taken
/// whatever holds. Where no step takes it, the goal breaks with the
/// uncovered pair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PairCovered<'m> {
    /// The pair, of the machine it is a pair of.
    pub pair: Pair<'m>,
}

/// A case of a transition below others: some value it takes is one the
/// cases above it do not, so it is taken.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CaseTaken<'m> {
    /// The case's step.
    pub step: StepRef<'m>,
}

/// A rule of a state a machine is held to: it holds in some state the machine
/// starts in, with the rules that bear on it there. It holds in some with an
/// instance of each other machine those read that runs many, too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Starts<'m> {
    /// The rule.
    pub rule: Declared<'m, kind::Rule>,
    /// The machine.
    pub machine: Declared<'m, kind::Machine>,
}

/// A rule of the design that no step is held to, since no step writes what
/// it reads: it holds of the values it reads in any state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Holds<'m> {
    /// The rule.
    pub rule: Declared<'m, kind::Rule>,
}

impl<'m> Holds<'m> {
    /// What it is asked with in `model` where other rules or where a machine
    /// starts bear on it.
    pub(crate) fn beside(&self, model: &'m Modelled) -> Option<Start<'m>> {
        let start = model.rests_with(self.rule.id());
        start.filter(|start| !start.is_alone())
    }
}

/// An op whose `clock.limit` is a bound its server proves: every call of it
/// that a step of a machine takes answers within the limit's most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Answers<'m> {
    /// The op.
    pub op: Declared<'m, kind::Op>,
}

/// A function or a definition with no body, of which its contract or a rule
/// under it states something: at each input it takes, some value meets that, and the
/// answer `via met_by` on it states does, where there is one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CanGive<'m> {
    /// The function or the definition.
    pub of: Declared<'m, kind::CallableDecl>,
}

impl CanGive<'_> {
    /// Whether the design states the answer that is asked about.
    pub(crate) fn states_an_answer(&self) -> bool {
        self.of.met_by().is_some()
    }

    /// What a break of it says, before the name of what it is asked of.
    pub(crate) fn unmet(&self) -> &'static str {
        if self.states_an_answer() {
            "the answer `via met_by` states does not meet what is stated of "
        } else {
            "no value meets what is stated of "
        }
    }
}

/// A call back to a function that states a number by `via ends_by`: it makes the number
/// less and keeps it at or above zero, or, where not `strictly`, no greater. Nothing that
/// rests on one of `unended` is given, as an equation of one that does not end can be false.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Falls<'m> {
    /// The call, with both numbers.
    pub asked: Arc<CountedCall<'m>>,
    /// The functions of which it is asked whether they end.
    pub unended: Arc<Unended>,
    /// Whether it asks for less.
    pub strictly: bool,
}

impl Falls<'_> {
    /// What it asks, in words.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let (from, to) = (&self.asked.from, &self.asked.to);
        let than = if from.of == to.of {
            CitedText::new().text("before it")
        } else {
            from.said()
        };
        let [is, kept] = if self.strictly {
            [" is less for this call than ", " and at or above zero"]
        } else {
            [" is no greater for this call than ", ""]
        };
        to.said().text(is).then(&than).text(kept)
    }
}

/// A rule the model check asks, computed once over the model: it reads
/// the design's own nodes, which are the same in every state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OverModel<'m> {
    /// The rule.
    pub rule: Declared<'m, kind::Rule>,
}

/// A rule over the values the design declares of a std record, for each
/// tuple of them whose latest-declared member is `at`'s last, or, where
/// that is none, each tuple of values no line declares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OverDeclared<'m> {
    /// The rule's tuples asked.
    pub at: RangeAt<'m>,
}

/// A state of a machine: the initial state reaches it, whatever value each
/// choice of state takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reached<'m> {
    /// The state.
    pub state: State<'m>,
}

/// A state of a machine that is not terminal: wherever the initial state
/// reaches it, a case leaves it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Leaves<'m> {
    /// The state.
    pub state: State<'m>,
}

/// A machine: from each state a run of it comes to, the run can go on to a
/// terminal state or an exit, or, where it has neither, to another state. A
/// state no case leaves is asked of by [`Leaves`] alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ends<'m> {
    /// The machine.
    pub machine: MachineRef<'m>,
}

impl Ends<'_> {
    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        let of = (CitedText::new().text("each run of ")).cite(self.machine.declared().path());
        of.text(if self.machine.has_end() {
            " can go on to an end"
        } else {
            " can go on out of the state it is in"
        })
    }
}

/// A rule a machine is held to, across one of its steps: after it where it
/// held before, or across it where it reads what the step leaves. The
/// facts in force are the step's and the machine's rules before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keeps<'m> {
    /// The rule, with the step it is asked across.
    pub held: HeldRule<'m>,
}

/// A rule over the collection a machine runs an instance for each member
/// of, across a step of one instance: the collection after it holds that
/// member as the step leaves it, and every other member as it was.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Instances<'m> {
    /// The rule, with the step of one instance it is asked across.
    pub member: MemberRule<'m>,
}

/// A refinement a place's type asks, of the place after a step that writes
/// it. The place's type is the one the machine's model gives it, and where
/// it gives none the goal is undecided as not modelled.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StillMeets<'m> {
    /// The refinement and the place whose type asks it.
    pub refinement: Refinement<'m>,
}

/// A refinement a place's type asks, of the place after one call of a
/// writing definition that writes it, from every value of the provider and
/// every input that meet their types.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LeftWithin<'m> {
    /// The refinement and the place whose type asks it.
    pub refinement: DefinitionRefinement<'m>,
}

impl LeftWithin<'_> {
    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        (CitedText::new().then(&self.refinement.definition().said()))
            .text(" leaves a place it writes within the refinement ")
            .cite(self.refinement.written().stated_by().path())
            .text(" states")
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        (CitedText::new().then(&self.refinement.definition().said()))
            .text(" leaves ")
            .then(shown)
            .text(" outside the refinement ")
            .cite(self.refinement.written().stated_by().path())
            .text(" states")
    }
}

/// The rules that say what a step does, those of its calls and those that
/// serve its op, can all hold where it is taken.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CanTake<'m> {
    /// The step.
    pub step: Taken<'m>,
}

/// A step whose rules a [`CanTake`] asks of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Taken<'m> {
    /// A step of a machine.
    Machine(StepRef<'m>),
    /// One call of a writing definition, from every value of its provider
    /// and every input: the step of its op.
    Definition(Declared<'m, kind::Answer>),
}

impl<'m> CanTake<'m> {
    /// The error a part it reads holds: its machine's, or the definition's.
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        match self.step {
            Taken::Machine(step) => step.failure(),
            Taken::Definition(answer) => Declared::<kind::CallableDecl>::from(answer).open().err(),
        }
    }

    /// Whether rules that serve its op say what the step does.
    fn is_served(&self) -> bool {
        match self.step {
            Taken::Machine(step) => step.serves().next().is_some(),
            Taken::Definition(_) => false,
        }
    }

    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        let of = CitedText::<Cited>::new().text(if self.is_served() {
            "the rules of "
        } else {
            "the rules of the calls of "
        });
        match self.step {
            Taken::Machine(step) => of
                .then(&step.said_of_machine())
                .text(" can all hold where it is taken"),
            Taken::Definition(answer) => of
                .then(&Declared::<kind::CallableDecl>::from(answer).said())
                .text(" can all hold where it is called"),
        }
    }

    /// Its break in one sentence, around `shown`, the rules that cannot all hold.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        let of = CitedText::<Cited>::new();
        let taken = match self.step {
            Taken::Machine(step) => of.then(&step.said_of_machine()).text(" can be taken"),
            Taken::Definition(answer) => of
                .then(&Declared::<kind::CallableDecl>::from(answer).said())
                .text(" can be called"),
        };
        let rules = if self.is_served() {
            ", and the rules of its op cannot all hold: "
        } else {
            ", and the rules of its calls cannot all hold: "
        };
        taken.text(rules).then(shown)
    }

    /// Its break in one sentence when a call's preconditions do not hold in every
    /// reachable pre-state.
    pub(crate) fn unmet(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        let of = CitedText::<Cited>::new();
        let head = match self.step {
            Taken::Machine(step) => of.then(&step.said_of_machine()),
            Taken::Definition(answer) => {
                of.then(&Declared::<kind::CallableDecl>::from(answer).said())
            }
        };
        head.text(" ").then(shown)
    }
}

/// A limit a guard of a machine states, across one step of a machine:
/// after it, where it and the limits assumed held before it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeepsLimit<'m> {
    /// The limit.
    pub limit: Limit<'m>,
    /// The step, of any machine.
    pub step: StepRef<'m>,
    /// The other limits held before the step.
    pub assumed: Vec<Limit<'m>>,
}

/// Each form asked of one machine's reach or of one of its steps, asked as
/// a goal by its case of the reach's or the step's goal.
macro_rules! of_machine {
    ($($reach:ident($form:ty)),* ; $($asked:ident($step:ty)),*) => {
        $(
            impl<'m> From<$form> for Goal<'m> {
                fn from(goal: $form) -> Goal<'m> {
                    Goal(GoalForms::Reach(ReachGoal::$reach(goal)))
                }
            }
        )*
        $(
            impl<'m> From<$step> for Goal<'m> {
                fn from(goal: $step) -> Goal<'m> {
                    Goal(GoalForms::Step(StepGoal::$asked(goal)))
                }
            }
        )*
    };
}

of_machine! {
    Reached(Reached<'m>),
    Leaves(Leaves<'m>);
    Keeps(Keeps<'m>),
    Instances(Instances<'m>),
    StillMeets(StillMeets<'m>),
    KeepsLimit(KeepsLimit<'m>)
}
