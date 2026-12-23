//! The form a body is of: which declaration's expressions its terms are,
//! and what each of them is there. A form of one expression holds that
//! term, and a rule, an effect and a transition name each of theirs, so a
//! reader of a rule's occasion never takes it from a place in a list.

use fair_base::{Cited, CitedText, Is, Name, Parts};
use fair_lang_base::{Diagnosed, Leaf, MapParts, Reported};
use fair_lang_derive::Group;
use fair_names::language::Discharge;
use fair_names::symbols::{
    AnswerId, Callable, ConstId, Doer, EffectId, FieldId, FnId, Group as _, Holder, MachineId,
    MethodId, OpId, RecordId, RuleId, SubsetId, Symbols, ValueId, VariantId,
};
use fair_syntax::{Grade, GradeWeight, NodeRef};

use crate::model::handles::State;
use crate::model::machine::{Asked, Event, OtherwiseAnswer};
use fair_terms::{Arose, Callee, FormBound, Kept, Terms, Version, Viewed as ViewedTerms};
use fair_types::StateSet;
use fair_types::asks::RefineId;

pub mod occasion;
pub(crate) mod reads;
pub(crate) mod shaped;
pub mod stands;

use occasion::Occasion;
use stands::RuleStands;

/// A transition, by its line.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct StepLine(pub(crate) NodeRef);

/// What the node that carries an attribute binds for it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Carrier<V: Version = Kept> {
    /// A function's or an effect's parameters, in the signature's order.
    Params(Box<[V::Local]>),
    /// An op's `input`.
    Input(FormBound<V>),
    /// Nothing.
    Nothing,
}

/// A function's body: its parameters and its value. A definition's
/// parameters are `this` and, where its op takes one, `input`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct FnParts<V: Version = Kept> {
    /// The function or the definition.
    pub of: Callable,
    /// The local of each parameter, in the signature's order.
    pub params: Box<[V::Local]>,
    /// Its value, or its cases.
    pub root: V::Term,
}

/// A refinement's condition, over `self`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct CondParts<V: Version = Kept> {
    /// The refinement.
    pub of: RefineId,
    /// `self`, the value it is asked of.
    pub itself: FormBound<V>,
    /// The condition.
    pub root: V::Term,
}

/// The value of a const, a default or a declared value.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct ValueParts<V: Version = Kept> {
    /// What it is the value of.
    pub of: Valued,
    /// The value.
    pub root: V::Term,
}

/// A rule under a function or an effect: the routine and what the rule
/// binds of it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct Under<R, V: Version = Kept> {
    /// The routine.
    pub of: R,
    /// The local of each of its parameters, in the signature's order.
    pub params: Box<[V::Local]>,
    /// `result`, what it gives, where it gives one.
    pub result: FormBound<V>,
}

/// The expressions of a rule.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct RuleParts<V: Version = Kept> {
    /// The rule.
    pub rule: RuleId,
    /// Where it stands, with what that binds.
    pub stands: RuleStands<V>,
    /// The steps its `when` names, each event with the pattern of its
    /// fields where it is written with one. None: every step, or every
    /// state.
    pub on: Box<[Taken<V>]>,
    /// How strongly it binds, which [`RuleParts::binds`] reads.
    pub grade: Grade,
    /// How it is shown to hold.
    pub by: Result<Discharge, Reported>,
    /// The condition of its `when`.
    pub when: Option<V::Term>,
    /// What it states.
    pub then: V::Term,
    /// The inputs, in parameter order, where the ops its `when` names take any.
    pub inputs: Box<[FormBound<V>]>,
    /// `answer`, where the ops its `when` names answer with one.
    pub answer: FormBound<V>,
    /// `this`, the value that answers, where the ops its `when` names are
    /// of one interface.
    pub this: FormBound<V>,
}

impl<V: Version> RuleParts<V> {
    pub(crate) fn binds(&self) -> Option<(GradeWeight, Result<Discharge, &Reported>)> {
        let weight = self.grade.breaks()?;
        Some((weight, self.by.as_ref().copied()))
    }

    /// How it is shown to hold, as written, whatever its grade.
    ///
    /// # Errors
    /// Its `by` names no way.
    pub fn discharge(&self) -> Result<Discharge, &Reported> {
        self.by.as_ref().copied()
    }

    pub(crate) fn ops(&self) -> impl Iterator<Item = OpId> + '_ {
        self.on.iter().filter_map(|on| on.occasion.op())
    }

    #[must_use]
    pub(crate) fn names_steps(&self) -> bool {
        !self.on.is_empty()
    }

    /// How a step that takes `event` asks it, each subset's events as
    /// `held` lists them: on every step where its `when` names none; else
    /// not at all, on each step that takes it where any step it names is
    /// written with no pattern, or where the pattern of its fields matches.
    #[must_use]
    pub(crate) fn asked<'h>(
        &self,
        event: Event,
        held: impl Fn(SubsetId) -> &'h [VariantId],
    ) -> Asked<V::Pat> {
        if self.on.is_empty() {
            return Asked::Plain;
        }
        let mut asked = Asked::No;
        for taken in &self.on {
            if !taken.occasion.events(&held).any(|one| one == event) {
                continue;
            }
            asked = match (asked, taken.fields) {
                (Asked::Plain, _) | (_, None) => Asked::Plain,
                (Asked::Matching(first), Some(_)) => Asked::Matching(first),
                (Asked::No, Some(pat)) => Asked::Matching(pat),
            };
        }
        asked
    }
    #[must_use]
    pub(crate) fn callable(&self) -> Option<Callable> {
        self.stands.callable()
    }

    #[must_use]
    pub(crate) const fn doer(&self) -> Option<Doer> {
        self.stands.doer()
    }

    #[must_use]
    pub(crate) fn callee(&self) -> Option<Callee> {
        self.stands.callee()
    }

    #[must_use]
    pub(crate) const fn machine(&self) -> Option<MachineId> {
        self.stands.machine()
    }

    /// Where the rule stands.
    #[must_use]
    pub fn stands(&self) -> &RuleStands<V> {
        &self.stands
    }

    pub(crate) fn params(&self) -> &[V::Local] {
        self.stands.params()
    }

    pub(crate) const fn result(&self) -> Option<V::Local> {
        self.stands.result()
    }
}

/// A kept rule's parts together with what its conditions read, classified once
/// when the rule body is kept.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct KeptRule {
    /// The rule's elaborated parts.
    pub(crate) parts: RuleParts,
    pub(crate) reads: reads::RuleReads,
}

/// The expressions of an effect's own line.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct EffectParts<V: Version = Kept> {
    /// The effect or the definition.
    pub effect: Doer,
    /// The local of each of its parameters, in the signature's order.
    pub params: Box<[V::Local]>,
    /// The places it reads.
    pub reads: Box<[V::Term]>,
    /// The places it writes.
    pub writes: Box<[V::Term]>,
    /// The calls it makes, in order.
    pub does: Box<[Does<V>]>,
}

/// `StepOn`'s form of an op served: the op, with what it binds.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct Served<V: Version = Kept> {
    /// The op.
    pub op: OpId,
    /// The bound input parameters, in signature order.
    pub inputs: Box<[FormBound<V>]>,
    /// The pattern of the single input's fields, where the transition writes one.
    pub fields: Option<V::Pat>,
}

/// One target of a transition: its own, or one case line's.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct CaseParts<V: Version = Kept> {
    /// The condition of its case line. None: `else`, `or`, or the transition's one target.
    pub guard: Option<V::Term>,
    /// Whether this case is a nondeterministic `| or` branch.
    pub nondet: bool,
    /// Where it goes.
    pub to: Result<Goes, Reported>,
    /// The calls it makes, in order.
    pub does: Box<[Does<V>]>,
    /// What this case answers when serving an op, if stated via `gives`.
    pub answer: Option<V::Term>,
}

/// The expressions of a transition.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct StepParts<V: Version = Kept> {
    /// The transition's line.
    pub at: NodeRef,
    /// The machine it is a transition of.
    pub machine: MachineId,
    /// How strongly it binds: `must` offers it, and `may` and `should` allow it and require
    /// nothing.
    pub grade: Grade,
    /// The states it leaves, one set for each name written.
    pub from: Result<Box<[StateSet]>, Reported>,
    /// What takes it.
    pub on: Box<[StepOn<V>]>,
    /// The condition it is taken under.
    pub when: Option<V::Term>,
    /// Its targets in order.
    pub cases: Box<[CaseParts<V>]>,
}

/// Where an attribute is written, which names its body.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct AttrSite {
    /// The last name of the path that names its record.
    pub at: NodeRef,
    /// The node that carries it.
    pub on: Holder,
}

/// The record an attribute gives and each field it gives.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct AttrOf<V: Version = Kept> {
    /// The attribute's record.
    pub record: RecordId,
    /// The fields given, in the record's order.
    pub given: Box<[(FieldId, V::Term)]>,
}

/// The items of an attribute.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum AttrParts<V: Version = Kept> {
    /// Each field given, with its value.
    Of(AttrOf<V>),
    /// An attribute that is an error: what was read of it.
    Failed(Box<[V::Term]>),
}

impl<V: Version> AttrParts<V> {
    /// The fields given by the attribute, none if it failed to elaborate.
    #[must_use]
    pub(crate) const fn of(&self) -> Option<&AttrOf<V>> {
        match self {
            AttrParts::Of(of) => Some(of),
            AttrParts::Failed(_) => None,
        }
    }
}

/// One step of a `do` list: `unwind`, or a call.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum Does<V: Version = Kept> {
    /// `unwind`: the undo of each effect taken, newest first.
    Unwind,
    /// A call of an effect or an op, with its arguments.
    Call(V::Term),
}

impl<V: Version> Does<V> {
    #[must_use]
    pub(crate) const fn call(&self) -> Option<V::Term> {
        match self {
            Does::Call(term) => Some(*term),
            Does::Unwind => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Leaf, Is)]
#[is(on = Goes)]
enum Destination {
    State(StateSet),
    Exit,
    Stay,
    Refuse,
}

/// Where one case of a transition, or a step of a machine, goes.
#[derive(Clone, Debug, Diagnosed, Leaf)]
pub struct Goes(Destination);

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum GoesKey<'s> {
    States(Vec<&'s Name>),
    Exit,
    Stay,
    Refuse,
}

impl Goes {
    /// A transition target going to one of `states`.
    #[must_use]
    pub const fn to_states(states: StateSet) -> Goes {
        Goes(Destination::State(states))
    }

    /// A transition target that exits the machine.
    pub const EXIT: Goes = Goes(Destination::Exit);

    /// A transition target that keeps the machine in its current state.
    pub const STAY: Goes = Goes(Destination::Stay);

    /// A transition target that refuses the event.
    pub const REFUSE: Goes = Goes(Destination::Refuse);

    pub(crate) const fn state(&self) -> Option<&StateSet> {
        match &self.0 {
            Destination::State(states) => Some(states),
            Destination::Exit | Destination::Stay | Destination::Refuse => None,
        }
    }

    /// Whether it exits the machine or refuses the event.
    #[must_use]
    pub(crate) const fn exits_or_refuses(&self) -> bool {
        match self.0 {
            Destination::Exit | Destination::Refuse => true,
            Destination::State(_) | Destination::Stay => false,
        }
    }

    /// Whether it exits the machine.
    #[must_use]
    pub(crate) const fn exits(&self) -> bool {
        match self.0 {
            Destination::Exit => true,
            Destination::State(_) | Destination::Stay | Destination::Refuse => false,
        }
    }

    /// Whether it keeps the machine in the state it left.
    #[must_use]
    pub(crate) const fn stays(&self) -> bool {
        match self.0 {
            Destination::Stay => true,
            Destination::State(_) | Destination::Exit | Destination::Refuse => false,
        }
    }

    #[must_use]
    pub(crate) const fn moves(&self) -> bool {
        match self.0 {
            Destination::State(_) | Destination::Exit => true,
            Destination::Stay | Destination::Refuse => false,
        }
    }

    /// Whether it can move the machine out of `state`.
    #[must_use]
    pub(crate) fn moves_out_of(&self, state: State<'_>) -> bool {
        match &self.0 {
            Destination::State(states) => states.each().iter().any(|to| *to != state.id()),
            Destination::Exit => true,
            Destination::Stay | Destination::Refuse => false,
        }
    }

    #[must_use]
    pub(crate) fn said(&self, symbols: &Symbols) -> CitedText<Cited> {
        match &self.0 {
            Destination::State(states) => {
                let mut said = CitedText::new();
                for (at, one) in states.each().iter().enumerate() {
                    if at > 0 {
                        said = said.text(" | ");
                    }
                    said = said.cite(symbols.path(one.symbol()));
                }
                said
            }
            Destination::Exit => CitedText::new().text("exit"),
            Destination::Stay => CitedText::new().text("stay"),
            Destination::Refuse => CitedText::new().text("refuse"),
        }
    }

    pub(crate) fn key<'s>(&self, symbols: &'s Symbols) -> GoesKey<'s> {
        match &self.0 {
            Destination::State(states) => GoesKey::States(
                (states.each().iter())
                    .map(|one| symbols.get(one.symbol()).name())
                    .collect(),
            ),
            Destination::Exit => GoesKey::Exit,
            Destination::Stay => GoesKey::Stay,
            Destination::Refuse => GoesKey::Refuse,
        }
    }

    pub(crate) const fn otherwise(&self) -> Option<OtherwiseAnswer> {
        match self.0 {
            Destination::Stay => Some(OtherwiseAnswer::Stays),
            Destination::Refuse => Some(OtherwiseAnswer::Refuses),
            Destination::State(_) | Destination::Exit => None,
        }
    }
}

/// What names one body, of any form.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub(crate) enum BodyKey {
    Fn(FnId),
    Method(MethodId),
    Definition(AnswerId),
    Refinement(RefineId),
    Value(Valued),
    Rule(RuleId),
    Effect(EffectId),
    MethodFrame(MethodId),
    Frame(AnswerId),
    Transition(StepLine),
    Attribute(AttrSite),
}

impl From<Callable> for BodyKey {
    fn from(of: Callable) -> BodyKey {
        match of {
            Callable::Fn(of) => BodyKey::Fn(of),
            Callable::Method(of) => BodyKey::Method(of),
            Callable::Answer(of) => BodyKey::Definition(of),
        }
    }
}

impl From<Doer> for BodyKey {
    fn from(of: Doer) -> BodyKey {
        match of {
            Doer::Effect(of) => BodyKey::Effect(of),
            Doer::Method(of) => BodyKey::MethodFrame(of),
            Doer::Answer(of) => BodyKey::Frame(of),
        }
    }
}

impl BodyKey {
    pub(crate) const fn as_value(self) -> Option<Valued> {
        match self {
            BodyKey::Value(of) => Some(of),
            BodyKey::Fn(_)
            | BodyKey::Method(_)
            | BodyKey::Definition(_)
            | BodyKey::Refinement(_)
            | BodyKey::Rule(_)
            | BodyKey::Effect(_)
            | BodyKey::MethodFrame(_)
            | BodyKey::Frame(_)
            | BodyKey::Transition(_)
            | BodyKey::Attribute(_) => None,
        }
    }
}

/// A step a rule's `when` names: an op, an event or a subset's events, and
/// an event written with a pattern of its fields, `load { @full }`, with
/// that pattern, which matches the step's event as a transition's `on`
/// pattern does.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub struct Taken<V: Version = Kept> {
    /// What it names.
    pub occasion: Occasion,
    /// The pattern of the event's fields, with what it binds.
    pub fields: Option<V::Pat>,
}

/// What takes a transition: an event a pattern matches, or an op served.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum StepOn<V: Version = Kept> {
    /// An event the pattern matches, with what the pattern binds.
    Event(V::Pat),
    /// An op served.
    Op(Served<V>),
}

impl<V: Version> StepOn<V> {
    pub(crate) const fn op(&self) -> Option<OpId> {
        match self {
            StepOn::Op(served) => Some(served.op),
            StepOn::Event(_) => None,
        }
    }
}

impl StepOn {
    pub(crate) fn view<'b>(&self, terms: &'b Terms) -> StepOn<ViewedTerms<'b>> {
        match self {
            StepOn::Event(pat) => StepOn::Event(terms.pat(*pat)),
            StepOn::Op(served) => StepOn::Op(Served {
                op: served.op,
                inputs: served.inputs.iter().map(|one| one.viewed(terms)).collect(),
                fields: served.fields.map(|id| terms.pat(id)),
            }),
        }
    }
}

/// A declaration whose body is one value, read with nothing bound.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Valued {
    /// A `const` declaration.
    Const(ConstId),
    /// A record or variant field's default value.
    Default(FieldId),
    /// A declared value line.
    Line(ValueId),
}

impl Valued {
    /// The field whose default this is, none for a const or value line.
    #[must_use]
    pub(crate) const fn default_of(self) -> Option<FieldId> {
        match self {
            Valued::Default(field) => Some(field),
            Valued::Const(_) | Valued::Line(_) => None,
        }
    }

    /// Where an obligation arising in this value came from.
    #[must_use]
    pub fn arose(self) -> Arose {
        match self {
            Valued::Const(id) => Arose::Const(id),
            Valued::Default(id) => Arose::Default(id),
            Valued::Line(id) => Arose::Within(id.symbol()),
        }
    }
}
