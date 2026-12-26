//! What a rule is to the checks and the prover, read once from its parts:
//! which check asks it, whether the checker asks it, and what each call
//! of a function, a definition or an op assumes of it.

use crate::model::declared::{Declared, kind};
use fair_base::Name;
use fair_lang_base::Reported;
use fair_names::language::Discharge;
use fair_names::symbols::{Callable, Doer, Group as _, MachineId, RecordId, RuleId};
use fair_syntax::GradeWeight;

use crate::elaborated::Bodies;
use crate::form::KeptRule;
use crate::form::reads::RuleReads;
use crate::form::stands::RuleStands;
use crate::model::Modelled;
use crate::model::handles::Graded;
use crate::model::machine::{Across, Event, HeldWhen};
use crate::term::{Contract, Viewed, Viewing};
use fair_terms::{LocalRef, QuantifiedType, ReadBy, ReadDepth, TermRef};

/// What a rule is to the checks and the prover, read once from its parts.
/// Only [`Bodies::route`] makes one, and every reader of which check asks
/// a rule, whether the checker asks it, and what a call assumes of it
/// reads one.
#[derive(Clone, Copy, Debug)]
pub struct Route<'b> {
    bodies: &'b Bodies,
    rule: Viewed<'b, KeptRule>,
    reads: RuleReads,
}

/// A rule that holds at every call of a function, a definition or an op.
/// Only [`Route::promises`] makes one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Promise {
    pub(crate) rule: RuleId,
    pub(crate) of: ReadBy,
    kept: KeptBy,
}

/// How a promise is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum KeptBy {
    /// Each call assumes it, as this says.
    Calls(AtCalls),
    /// The checker asks it of the body for every input, and a call reads
    /// the body.
    Body,
}

/// The head of a rule's `then` that ranges over the values the design
/// declares of a std record, which the model check decides for each tuple
/// of them. Only [`Route::ranged`] makes one.
#[derive(Clone, Copy, Debug)]
pub struct DeclaredRange<'b> {
    /// The rule.
    pub(crate) rule: RuleId,
    /// The record whose declared values it ranges over.
    pub(crate) record: Declared<'b, kind::Record>,
    /// Quantified head (`vars`, `ty`, `filter`, `body`).
    pub(crate) head: QuantifiedType<'b>,
}

impl Bodies {
    /// The route of the rule `rule`, one of these bodies'.
    #[must_use]
    pub(crate) fn route<'b>(&'b self, rule: Viewed<'b, KeptRule>) -> Route<'b> {
        todo!()
    }

    /// Every promise of every layer's rules, std's first.
    pub(crate) fn promises(&self) -> impl Iterator<Item = Promise> + '_ {
        todo!()
    }
}

impl<'b> Route<'b> {
    /// The rule's sound body and how much a break of it matters, where
    /// the checker asks it, or why it does not: the one reading of the
    /// rule's grade, its `by` and its body.
    ///
    /// # Errors
    /// Why the checker does not ask it.
    pub(crate) fn asked(&self) -> Result<(Contract<'b>, GradeWeight), NotAsked> {
        todo!()
    }

    /// The rule's sound body, where the design takes it by assumption.
    pub(crate) fn assumed(&self) -> Option<Contract<'b>> {
        todo!()
    }

    /// The check that asks the rule: one under a function or a definition
    /// with no frame by the function check, one over the model by the model
    /// check, one under an effect or a writing definition by the check of
    /// each step that makes a call of it, and else the checks of steps and
    /// runs.
    pub(crate) fn asked_by(&self) -> AskingCheck {
        todo!()
    }

    /// Whether the rule says what a call does, which each goal over the call
    /// takes as given: one under an effect or a writing definition, or one of
    /// the design on an op.
    #[must_use]
    pub fn says_of_a_call(&self) -> bool {
        todo!()
    }

    /// The function or definition whose every input the function check
    /// asks the rule of. None for any other.
    #[must_use]
    pub(crate) fn for_inputs(&self) -> Option<Callable> {
        todo!()
    }

    /// The machine the rule stands on where the checks of steps and runs
    /// ask it, none for any other.
    #[must_use]
    pub(crate) fn machine(&self) -> Option<MachineId> {
        todo!()
    }

    /// Whether the progress check decides it, as it reads a run beyond one
    /// step.
    #[must_use]
    pub fn over_run(&self) -> bool {
        todo!()
    }

    /// Whether the model check decides it: once over the model, or for
    /// each value the design declares of a std record.
    #[must_use]
    pub fn over_model(&self) -> bool {
        todo!()
    }

    /// The head of its `then` that ranges over a std record's declared
    /// values, where the model check decides it for each, as the rule
    /// `rule`, whose route it is. None for any other rule or an unsound one.
    #[must_use]
    pub(crate) fn ranged(&self, rule: RuleId, model: &'b Modelled) -> Option<DeclaredRange<'b>> {
        todo!()
    }

    /// Whether the steps check asks it in any state, where `held` says
    /// whether a modelled machine is held to it: one over a run, or one of
    /// the design no machine is held to. A rule on an op no machine's step
    /// takes is the op's contract, which its component's step states, unless
    /// it reads over a run.
    pub(crate) fn in_any_state(&self, held: bool) -> bool {
        todo!()
    }

    /// How much of a run the rule reads, where the checks of steps and
    /// runs ask it: the model's `Build::held`.
    pub(crate) fn held_depth(&self) -> Option<ReadDepth> {
        todo!()
    }

    /// What the rule promises at every call: one promise for the function
    /// or the definition it stands under, or for each op its occasion
    /// names, where it is sound, states an expression, and is asked by the
    /// checker or assumed. A rule on an op of no component or machine is
    /// part of the op's contract unless it reads what a step holds.
    #[must_use]
    pub(crate) fn promises(&self) -> Vec<Promise> {
        todo!()
    }
}

impl<'b> Graded<'b> for DeclaredRange<'b> {
    fn rule(&self) -> Declared<'b, kind::Rule> {
        todo!()
    }
}

impl<'b> DeclaredRange<'b> {
    /// The record whose declared values this rule ranges over.
    #[must_use]
    pub const fn record(&self) -> Declared<'b, kind::Record> {
        todo!()
    }

    /// The quantified head of this ranged rule.
    #[must_use]
    pub const fn head(&self) -> &QuantifiedType<'b> {
        todo!()
    }

    /// The name of each local bound to a tuple's members, in order.
    pub fn names(&self) -> impl Iterator<Item = &'b Name> {
        todo!()
    }
}

impl Promise {
    /// The rule.
    #[must_use]
    pub(crate) fn rule(self, model: &Modelled) -> Declared<'_, kind::Rule> {
        todo!()
    }

    /// What it is to each call, where each call assumes it: it is no
    /// body's, which a call reads.
    #[must_use]
    pub(crate) const fn at_calls(self) -> Option<AtCalls> {
        todo!()
    }
}

/// The one check that asks a rule, which only [`Route::asked_by`] reads
/// and each of [`Route`]'s answers matches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AskingCheck {
    /// It reads the design's own nodes: the model check decides it once.
    Model,
    /// It ranges over the values the design declares of this std record:
    /// the model check decides it for each.
    Declared(RecordId),
    /// It stands under this function or definition: the function check
    /// asks it.
    Function(Callable),
    /// It stands under this effect or writing definition: it says what a
    /// call of it does, and the check of each step that makes one reads it.
    Doer(Doer),
    /// It holds of an op: asked across each step that takes the op, by how
    /// much of a run it reads, on the machine it stands on, none for a
    /// rule of the design.
    Op {
        depth: ReadDepth,
        machine: Option<MachineId>,
    },
    /// The checks of steps and runs ask it, by how much of a run it reads,
    /// on the machine it stands on, none for a rule of the design.
    Steps {
        depth: ReadDepth,
        machine: Option<MachineId>,
    },
}

/// When a machine is held to a rule that reads `depth`, where its `when`
/// names `events`, or none for a rule over a run, which the progress
/// check asks.
pub(crate) fn held_when(depth: ReadDepth, events: Option<Box<[Event]>>) -> Option<HeldWhen> {
    todo!()
}

/// What a promise each call assumes is: an assumption, or a contract the
/// checker asks of what gives the value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AtCalls {
    /// It is assumed, and nothing asks it.
    Assumption,
    /// The checker asks it of what gives the value, where no body of its
    /// own does: each definition of an op, or each call of a function or
    /// a definition with no body.
    Contract,
}

impl AtCalls {
    /// Whether the checker asks it of what gives the value, decided for
    /// each.
    #[must_use]
    pub const fn is_contract(self) -> bool {
        todo!()
    }
}

/// Why the checker does not ask a rule: it is graded `may`, assumed, or
/// its `by` names no way or its body failed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotAsked {
    /// It is graded `may`, which allows and requires nothing.
    May,
    /// It is shown by assumption: a fact assumed wherever it applies.
    Assumed,
    /// Its `by` names no way, or its body holds an error, shown as itself
    /// either way.
    Failed(Reported),
}

fair_base::words!(NotAsked: fair_base::Cited {
    NotAsked::May => ["may"],
    NotAsked::Assumed => ["by assumption"],
    NotAsked::Failed(_) => ["body failed"],
});

impl NotAsked {
    /// Whether it is graded `may`, which allows and requires nothing,
    /// decided for each.
    #[must_use]
    pub(crate) const fn allowed(&self) -> bool {
        todo!()
    }

    /// Whether it is assumed wherever it applies, decided for each.
    pub(crate) const fn assumed(&self) -> bool {
        todo!()
    }
}
