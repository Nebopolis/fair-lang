//! Goals: what a check asks the prover to show. The goals are one closed
//! enum of forms that name machines, steps, rules and places, never an
//! encoding, so a check writes them and the prover alone decides them.

use fair_base::{Cited, CitedText};
use fair_interp::interp::session::{Condition, SkolemPlan, Trusted};
use fair_interp::interp::trial::Trial;
use fair_interp::limit::Limit;
use fair_interp::range::RangeAt;
use fair_lang_base::Reported;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{
    Any, Declared, ObligationRef, Promised, RefinedDecl, Under, ValuedDecl, kind,
};
use fair_sema::model::handles::Graded as _;
use fair_sema::model::handles::{
    HeldRule, MachineRef, MemberRule, Overlap, Pair, Refinement, State, StepRef,
};
use fair_sema::model::lifespan::{EndRefinement, EndRule, EndStep};
use fair_sema::model::lines::Narrowing;
use fair_sema::model::lone::{Lone, LoneRefinement, LoneRule};
use fair_sema::model::start::Start;

use crate::lower::NoTerm;

mod goals;
mod reach_asked;
mod step_asked;

pub use goals::Goal;
pub(crate) use goals::GoalForms;
pub(crate) use reach_asked::{ReachAsked, ReachGoal, ReachKind};
pub(crate) use step_asked::StepGoal;

/// What a way of showing a goal is asked: a goal, or one part of the rule it asks. An
/// input that breaks a part breaks the rule.
#[derive(Clone, Copy, Debug)]
pub struct Posed<'g, 'm> {
    pub(crate) goal: &'g Goal<'m>,
    pub(crate) part: Option<&'g SkolemPlan<'m>>,
}

impl<'g, 'm> From<&'g Goal<'m>> for Posed<'g, 'm> {
    fn from(goal: &'g Goal<'m>) -> Posed<'g, 'm> {
        Posed { goal, part: None }
    }
}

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

/// What a [`CanGive`] goal asks to have a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ValueOf<'m> {
    /// A function, inherent op, or provider definition with no body.
    Callable(Declared<'m, kind::CallableDecl>),
    /// A `const` or field default with a free set or bounded hole.
    Valued(ValuedDecl<'m>),
    /// A refined type or record invariant on a declaration.
    Refined(RefinedDecl<'m>),
}

/// A declaration that is to have a value: a function or definition with no body
/// (at each input it takes, and met by its `via met_by` answer where it has one),
/// a free `const` or bounded hole, or a refined type or record invariant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CanGive<'m> {
    /// What is asked to have a value.
    pub(crate) target: ValueOf<'m>,
    /// The one condition that the answer is asked about, where it is not each.
    pub(crate) alone: Option<Condition<'m>>,
}

impl<'m> CanGive<'m> {
    /// It of each condition on what a call of `of` gives.
    #[must_use]
    pub const fn all(of: Declared<'m, kind::CallableDecl>) -> CanGive<'m> {
        CanGive {
            target: ValueOf::Callable(of),
            alone: None,
        }
    }

    /// It of a `const` or field default with a free set or bounded hole.
    #[must_use]
    pub const fn of_valued(of: ValuedDecl<'m>) -> CanGive<'m> {
        CanGive {
            target: ValueOf::Valued(of),
            alone: None,
        }
    }

    /// It of a refined type or record invariant on a declaration.
    #[must_use]
    pub const fn of_refined(of: RefinedDecl<'m>) -> CanGive<'m> {
        CanGive {
            target: ValueOf::Refined(of),
            alone: None,
        }
    }

    /// The callable it asks about, where it is of one.
    pub(crate) const fn callable(&self) -> Option<Declared<'m, kind::CallableDecl>> {
        match self.target {
            ValueOf::Callable(of) => Some(of),
            ValueOf::Valued(_) | ValueOf::Refined(_) => None,
        }
    }

    /// The declaration it is about.
    pub(crate) fn decl(&self) -> Declared<'m, Any> {
        match self.target {
            ValueOf::Callable(of) => of.any(),
            ValueOf::Valued(of) => of.declared(),
            ValueOf::Refined(of) => of.stated_by(),
        }
    }

    /// How a message names what it is asked of.
    pub(crate) fn said(&self) -> CitedText<Cited> {
        match self.target {
            ValueOf::Callable(of) => of.said(),
            ValueOf::Valued(of) => of.said(),
            ValueOf::Refined(of) => of.said(),
        }
    }

    /// The error its body or predicate holds, where it failed elaboration.
    pub(crate) fn open_err(&self) -> Option<&'m Reported> {
        match self.target {
            ValueOf::Callable(of) => of.open().err(),
            ValueOf::Valued(of) => of.open_err(),
            ValueOf::Refined(of) => of.open_err(),
        }
    }

    /// What names by `via holds_by` the rules that show it: a rule asked alone, where that
    /// names some, and else the function.
    pub(crate) fn named_on(&self) -> Declared<'m, Any> {
        match self.alone {
            Some(Condition::Rule(rule)) if !rule.holds_by().is_empty() => rule.any(),
            _ => self.decl(),
        }
    }

    /// Whether the design states the answer that is asked about.
    pub(crate) fn states_an_answer(&self) -> bool {
        match self.target {
            ValueOf::Callable(of) => of.met_by().is_some(),
            ValueOf::Valued(of) => of.met_by().is_some(),
            ValueOf::Refined(of) => of.met_by().is_some(),
        }
    }

    /// Whether `via met_by` may be written on what it asks about (and is not yet).
    pub(crate) fn can_state_an_answer(&self) -> bool {
        match self.target {
            ValueOf::Callable(of) => of.met_by().is_none(),
            ValueOf::Valued(of) => of.can_state_an_answer(),
            ValueOf::Refined(of) => of.can_state_an_answer(),
        }
    }

    /// Whether this asks about a `?` hole with no `interim` yet.
    pub(crate) fn can_state_an_interim(&self) -> bool {
        matches!(self.target, ValueOf::Valued(of) if of.is_hole() && of.interim().is_none())
    }

    /// Whether this asks about an inline refinement that cannot carry `via met_by`
    /// where written and would need a named `type` declaration first.
    pub(crate) fn is_inline_refinement(&self) -> bool {
        matches!(self.target, ValueOf::Refined(of) if of.is_inline())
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

/// A rule the model check asks, computed once over the model: it reads
/// the design's own nodes, which are the same in every state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OverModel<'m> {
    /// The rule.
    pub rule: Declared<'m, kind::Rule>,
}

/// A rule over the values the design declares of a record, for each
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

/// A rule of the design, across a step no machine takes: after it where it
/// held before, or across it where it reads what the step leaves. The step may
/// be taken in every state that meets the rules of the design.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeepsAlone<'m> {
    /// The rule, with the step it is asked across.
    pub rule: LoneRule<'m>,
}

impl KeepsAlone<'_> {
    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        (CitedText::new().then(&self.rule.step().said()))
            .text(" keeps ")
            .cite(self.rule.rule().path())
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        (CitedText::new().then(&self.rule.step().said()))
            .text(" breaks ")
            .cite(self.rule.rule().path())
            .then(shown)
    }
}

/// A refinement a place's type asks, of the place after a step no machine
/// takes that writes it, from every value it may be given.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LeftWithin<'m> {
    /// The refinement and the place whose type asks it.
    pub refinement: LoneRefinement<'m>,
}

impl LeftWithin<'_> {
    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        (CitedText::new().then(&self.refinement.step().said()))
            .text(" leaves a place it writes within the refinement ")
            .cite(self.refinement.written().stated_by().path())
            .text(" states")
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        (CitedText::new().then(&self.refinement.step().said()))
            .text(" leaves ")
            .then(shown)
            .text(" outside the refinement ")
            .cite(self.refinement.written().stated_by().path())
            .text(" states")
    }
}

/// A rule of the design, across an end step of a lifespan: after it where it
/// held before, or across it where it reads what the end step leaves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeepsEnd<'m> {
    /// The rule, with the end step it is asked across.
    pub rule: EndRule<'m>,
}

impl KeepsEnd<'_> {
    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        (CitedText::new().then(&self.rule.step().said()))
            .text(" keeps ")
            .cite(self.rule.rule().path())
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        let said = (CitedText::new().then(&self.rule.step().said()))
            .text(" breaks ")
            .cite(self.rule.rule().path())
            .then(shown);
        let mut set = self.rule.reads_of_a_start().peekable();
        if set.peek().is_none() {
            return said;
        }
        let mut said = said.text("; starting anew sets ");
        for (nth, place) in set.enumerate() {
            let apart = if nth > 0 { said.text(", ") } else { said };
            said = apart.then(&place.said());
        }
        said
    }
}

/// A refinement a place's type asks, of the place after an end step of a
/// lifespan that sets or writes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EndWithin<'m> {
    /// The refinement and the place whose type asks it.
    pub refinement: EndRefinement<'m>,
}

impl EndWithin<'_> {
    /// What it asks, in words an undecided finding names it by.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        (CitedText::new().then(&self.refinement.step().said()))
            .text(" leaves a place it writes within the refinement ")
            .cite(self.refinement.written().stated_by().path())
            .text(" states")
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        (CitedText::new().then(&self.refinement.step().said()))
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
    /// A step no machine takes, from every value it may be given.
    Lone(Lone<'m>),
    /// An end step of a lifespan whose start-outcome rules say what it sets.
    End(EndStep<'m>),
}

impl<'m> CanTake<'m> {
    /// The error a part it reads holds: its machine's, or that of what is called.
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        match self.step {
            Taken::Machine(step) => step.failure(),
            Taken::Lone(step) => step.failure(),
            Taken::End(step) => step.failure(),
        }
    }

    /// Whether rules that serve its op say what the step does.
    fn is_served(&self) -> bool {
        match self.step {
            Taken::Machine(step) => step.serves().next().is_some(),
            Taken::Lone(step) => step.doer().is_none(),
            Taken::End(_) => true,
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
            Taken::Lone(step) => (of.then(&step.said())).text(if self.is_served() {
                " can all hold where it is taken"
            } else {
                " can all hold where it is called"
            }),
            Taken::End(step) => of
                .then(&step.said())
                .text(" can all hold where it is taken"),
        }
    }

    /// Its break in one sentence, around `shown`, the rules that cannot all hold.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        let of = CitedText::<Cited>::new();
        let taken = match self.step {
            Taken::Machine(step) => of.then(&step.said_of_machine()).text(" can be taken"),
            Taken::Lone(step) => (of.then(&step.said())).text(if self.is_served() {
                " can be taken"
            } else {
                " can be called"
            }),
            Taken::End(step) => of.then(&step.said()).text(" can be taken"),
        };
        let rules = match self.step {
            Taken::End(_) => ", and the rules of its start cannot all hold: ",
            _ if self.is_served() => ", and the rules of its op cannot all hold: ",
            _ => ", and the rules of its calls cannot all hold: ",
        };
        taken.text(rules).then(shown)
    }

    /// Its break in one sentence when a call's preconditions do not hold in every
    /// reachable pre-state.
    pub(crate) fn unmet(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        let of = CitedText::<Cited>::new();
        let head = match self.step {
            Taken::Machine(step) => of.then(&step.said_of_machine()),
            Taken::Lone(step) => of.then(&step.said()),
            Taken::End(step) => of.then(&step.said()),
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
