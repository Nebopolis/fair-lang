//! What a rule is to the checks and the prover, read once from its parts:
//! which check asks it, whether the checker asks it, and what each call
//! of a function, a definition or an op assumes of it.

use crate::model::declared::{Declared, kind};
use fair_base::Name;
use fair_lang_base::Reported;
use fair_names::language::Warrant;
use fair_names::symbols::{Callable, Doer, Group as _, MachineId, RuleId};
use fair_syntax::GradeWeight;

use crate::elaborated::{Bodies, over_declared};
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
/// declares of a record type, which the model check decides for each tuple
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
        let reads = rule.parts().reads;
        Route {
            bodies: self,
            rule,
            reads,
        }
    }

    /// Every promise of every layer's rules, std's first.
    pub(crate) fn promises(&self) -> impl Iterator<Item = Promise> + '_ {
        (self.every::<RuleId>()).flat_map(|(_, rule)| self.route(rule).promises())
    }
}

impl<'b> Route<'b> {
    /// The rule's sound body and how much a break of it matters, where
    /// the checker asks it, or why it does not: the one reading of the
    /// rule's grade, what it rests on and its body.
    ///
    /// # Errors
    /// Why the checker does not ask it.
    pub(crate) fn asked(&self) -> Result<(Contract<'b>, GradeWeight), NotAsked> {
        let (weight, by) = self.rule.parts().parts.binds().ok_or(NotAsked::May)?;
        let by = by.map_err(|why| NotAsked::Failed(why.clone()))?;
        match by {
            Warrant::Check => {}
            Warrant::Fact => return Err(NotAsked::Assumed),
        }
        match self.rule.0 {
            Viewing::Sound(contract) => Ok((contract, weight)),
            Viewing::Unsound(unsound) => Err(NotAsked::Failed(unsound.error().clone())),
        }
    }

    /// The rule's sound body, where it is a fact of the outside world.
    pub(crate) fn assumed(&self) -> Option<Contract<'b>> {
        match (self.asked(), self.rule.0) {
            (Err(NotAsked::Assumed), Viewing::Sound(contract)) => Some(contract),
            _ => None,
        }
    }

    /// The check that asks the rule: one under a function or a definition
    /// with no frame by the function check, one over the model by the model
    /// check, one under an effect or a writing definition by the check of
    /// each step that makes a call of it, and else the checks of steps and
    /// runs.
    pub(crate) fn asked_by(&self) -> AskingCheck {
        let parts = self.rule.parts();
        let stands = match parts.parts.stands() {
            RuleStands::Function(under) => return AskingCheck::Function(under.of),
            // A writing definition's or framed inherent op's rules say what it does, as an effect's do.
            RuleStands::Writes(under) => return AskingCheck::Doer(Doer::Answer(under.of)),
            RuleStands::MethodFrame(under) => return AskingCheck::Doer(Doer::Method(under.of)),
            RuleStands::Effect(under) => Err(Doer::Effect(under.of)),
            RuleStands::Machine(machine) => Ok(Some(*machine)),
            RuleStands::Design => Ok(None),
        };
        if let Some(asked) = self.reads.asked() {
            return asked;
        }
        let machine = match stands {
            Err(doer) => return AskingCheck::Doer(doer),
            Ok(machine) => machine,
        };
        let depth = match self.rule.0 {
            Viewing::Unsound(_) => ReadDepth::State,
            Viewing::Sound(contract) => {
                let each = contract.when().into_iter().chain([contract.then()]);
                each.map(TermRef::extent).max().unwrap_or(ReadDepth::State)
            }
        };
        if parts.parts.ops().next().is_some() {
            AskingCheck::Op { depth, machine }
        } else {
            AskingCheck::Steps { depth, machine }
        }
    }

    /// Whether the rule says what a call does, which each goal over the call
    /// takes as given: one under an effect or a writing definition, or one of
    /// the design on an op.
    #[must_use]
    pub fn says_of_a_call(&self) -> bool {
        match self.asked_by() {
            AskingCheck::Doer(_) => true,
            AskingCheck::Op { depth, machine } => machine.is_none() && !depth.over_run(),
            AskingCheck::Model
            | AskingCheck::Declared
            | AskingCheck::Function(_)
            | AskingCheck::Steps { .. } => false,
        }
    }

    /// The function or definition whose every input the function check
    /// asks the rule of. None for any other.
    #[must_use]
    pub(crate) fn for_inputs(&self) -> Option<Callable> {
        match self.asked_by() {
            AskingCheck::Function(callable) => Some(callable),
            AskingCheck::Model
            | AskingCheck::Declared
            | AskingCheck::Doer(_)
            | AskingCheck::Op { .. }
            | AskingCheck::Steps { .. } => None,
        }
    }

    /// The machine the rule stands on where the checks of steps and runs
    /// ask it, none for any other.
    #[must_use]
    pub(crate) fn machine(&self) -> Option<MachineId> {
        match self.asked_by() {
            AskingCheck::Op { machine, .. } | AskingCheck::Steps { machine, .. } => machine,
            AskingCheck::Model
            | AskingCheck::Declared
            | AskingCheck::Function(_)
            | AskingCheck::Doer(_) => None,
        }
    }

    /// Whether the progress check decides it, as it reads a run beyond one
    /// step.
    #[must_use]
    pub fn over_run(&self) -> bool {
        match self.asked_by() {
            AskingCheck::Op { depth, .. } | AskingCheck::Steps { depth, .. } => depth.over_run(),
            AskingCheck::Model
            | AskingCheck::Declared
            | AskingCheck::Function(_)
            | AskingCheck::Doer(_) => false,
        }
    }

    /// Whether the model check decides it: once over the model, or for
    /// each value the design declares of a record type.
    #[must_use]
    pub fn over_model(&self) -> bool {
        match self.asked_by() {
            AskingCheck::Model | AskingCheck::Declared => true,
            AskingCheck::Function(_)
            | AskingCheck::Doer(_)
            | AskingCheck::Op { .. }
            | AskingCheck::Steps { .. } => false,
        }
    }

    /// The head of its `then` that ranges over a record type's declared
    /// values, where the model check decides it for each, as the rule
    /// `rule`, whose route it is. None for any other rule or an unsound one.
    #[must_use]
    pub(crate) fn ranged(&self, rule: RuleId, model: &'b Modelled) -> Option<DeclaredRange<'b>> {
        match self.asked_by() {
            AskingCheck::Declared => {}
            AskingCheck::Model
            | AskingCheck::Function(_)
            | AskingCheck::Doer(_)
            | AskingCheck::Op { .. }
            | AskingCheck::Steps { .. } => return None,
        }
        let Viewing::Sound(contract) = self.rule.0 else {
            return None;
        };
        let (record, head) = over_declared(contract.then(), model.signed(), model.vocab())?;
        Some(DeclaredRange {
            rule,
            record: Declared::of(model, record.symbol()),
            head,
        })
    }

    /// Whether the steps check asks it in any state, where `held` says
    /// whether a modelled machine is held to it: one over a run, or a state
    /// rule of the design no machine is held to. A rule across steps says
    /// nothing of a state. A rule on an op no machine's step takes is the
    /// op's contract, which its component's step states, unless it reads over
    /// a run.
    pub(crate) fn in_any_state(&self, held: bool) -> bool {
        match self.asked_by() {
            AskingCheck::Op { depth, .. } => depth.over_run(),
            AskingCheck::Steps { depth, machine } => {
                let is_across = !depth.one_state() || self.rule.parts().parts.names_steps();
                depth.over_run() || (!held && machine.is_none() && !is_across)
            }
            AskingCheck::Model
            | AskingCheck::Declared
            | AskingCheck::Function(_)
            | AskingCheck::Doer(_) => false,
        }
    }

    /// How much of a run the rule reads, where the checks of steps and
    /// runs ask it: the model's `Build::held`.
    pub(crate) fn held_depth(&self) -> Option<ReadDepth> {
        match self.asked_by() {
            AskingCheck::Op { depth, .. } | AskingCheck::Steps { depth, .. } => Some(depth),
            AskingCheck::Model
            | AskingCheck::Declared
            | AskingCheck::Function(_)
            | AskingCheck::Doer(_) => None,
        }
    }

    /// What the rule promises at every call: one promise for the function
    /// or the definition it stands under, or for each op its occasion
    /// names, where it is sound, states an expression, and is asked by the
    /// checker or assumed. A rule on an op of no component or machine is
    /// part of the op's contract unless it reads what a step holds.
    #[must_use]
    pub(crate) fn promises(&self) -> Vec<Promise> {
        let Viewing::Sound(sound) = self.rule.0 else {
            return Vec::new();
        };
        let parts = sound.parts;
        let checked = match self.asked() {
            Ok(_) => true,
            Err(why) if why.assumed() => false,
            Err(_) => return Vec::new(),
        };
        let promise = |of: ReadBy, bodied: bool| Promise {
            rule: parts.parts.rule,
            of,
            kept: match (checked, bodied) {
                (false, _) => KeptBy::Calls(AtCalls::Assumption),
                (true, false) => KeptBy::Calls(AtCalls::Contract),
                (true, true) => KeptBy::Body,
            },
        };
        let held = self.bodies;
        let callable =
            |callable: Callable| vec![promise(callable.into(), held.gives_by_body(callable))];
        let design = || {
            // A rule that reads what a step holds, or its after-value, is a step's;
            // `this'` and `input'` are what a writing op itself changes.
            let stepped = (parts.parts.when.into_iter().chain([parts.parts.then]))
                .any(|term| sound.terms.term(term).reads_state());
            if stepped {
                return Vec::new();
            }
            parts
                .parts
                .ops()
                .map(|op| promise(ReadBy::Op(op), false))
                .collect()
        };
        // A function's or a definition's rule promises for it, a design's for
        // each op its occasion names, and a machine's or a plain effect's for none.
        let stands = parts.parts.stands();
        match stands {
            RuleStands::Design => design(),
            RuleStands::Function(_)
            | RuleStands::Effect(_)
            | RuleStands::MethodFrame(_)
            | RuleStands::Writes(_)
            | RuleStands::Machine(_) => stands.callable().map_or_else(Vec::new, callable),
        }
    }
}

impl<'b> Graded<'b> for DeclaredRange<'b> {
    fn rule(&self) -> Declared<'b, kind::Rule> {
        Declared::of(self.record.model, self.rule.symbol())
    }
}

impl<'b> DeclaredRange<'b> {
    /// The record whose declared values this rule ranges over.
    #[must_use]
    pub const fn record(&self) -> Declared<'b, kind::Record> {
        self.record
    }

    /// The quantified head of this ranged rule.
    #[must_use]
    pub const fn head(&self) -> &QuantifiedType<'b> {
        &self.head
    }

    /// The name of each local bound to a tuple's members, in order.
    pub fn names(&self) -> impl Iterator<Item = &'b Name> {
        self.head.vars().map(LocalRef::name)
    }
}

impl Promise {
    /// The rule.
    #[must_use]
    pub(crate) fn rule(self, model: &Modelled) -> Declared<'_, kind::Rule> {
        Declared::of(model, self.rule.symbol())
    }

    /// What it is to each call, where each call assumes it: it is no
    /// body's, which a call reads.
    #[must_use]
    pub(crate) const fn at_calls(self) -> Option<AtCalls> {
        match self.kept {
            KeptBy::Calls(at) => Some(at),
            KeptBy::Body => None,
        }
    }
}

/// The one check that asks a rule, which only [`Route::asked_by`] reads
/// and each of [`Route`]'s answers matches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AskingCheck {
    /// It reads the design's own nodes: the model check decides it once.
    Model,
    /// It ranges over the values the design declares of a record type: the
    /// model check decides it for each.
    Declared,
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
    if depth.over_run() {
        None
    } else if let Some(events) = events {
        Some(HeldWhen::Across(Across::on(events)))
    } else if depth.one_state() {
        Some(HeldWhen::State)
    } else {
        Some(HeldWhen::Across(Across::every()))
    }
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
        match self {
            AtCalls::Contract => true,
            AtCalls::Assumption => false,
        }
    }
}

/// Why the checker does not ask a rule: it is graded `may`, assumed, or
/// its `by` names no way or its body failed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotAsked {
    /// It is graded `may`, which allows and requires nothing.
    May,
    /// It is a fact of the outside world, assumed wherever it applies.
    Assumed,
    /// Its `by` names no way, or its body holds an error, shown as itself
    /// either way.
    Failed(Reported),
}

fair_base::words!(NotAsked: fair_base::Cited {
    NotAsked::May => ["may"],
    NotAsked::Assumed => ["a fact of the outside world"],
    NotAsked::Failed(_) => ["body failed"],
});

impl NotAsked {
    /// Whether it is graded `may`, which allows and requires nothing,
    /// decided for each.
    #[must_use]
    pub(crate) const fn allowed(&self) -> bool {
        match self {
            NotAsked::May => true,
            NotAsked::Assumed | NotAsked::Failed(_) => false,
        }
    }

    /// Whether it is assumed wherever it applies, decided for each.
    pub(crate) const fn assumed(&self) -> bool {
        match self {
            NotAsked::Assumed => true,
            NotAsked::May | NotAsked::Failed(_) => false,
        }
    }
}
