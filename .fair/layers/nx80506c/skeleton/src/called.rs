//! What a call calls and what a step makes, each an enum: a reader asks its
//! facts or matches it.

use fair_base::Name;
use fair_lang_base::{Diagnosed, Leaf, Reported};

use fair_names::symbols::forms::{FormLocal, ValueCall};
use fair_names::symbols::{
    AnswerId, Callable, Doer, EffectId, FnId, Generic, Group, MethodId, OpId, ParamId, Routine,
    Sym, Symbols,
};
use fair_types::kind::TyId;
use fair_types::{FnSig, MethodSig, OpSig, Signatures};

use crate::ReadDepth;

/// What is called: a function, what a step makes, or an op's answer on a
/// value. A reader asks its facts or matches it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum Callee {
    /// A function.
    Fn(FnId),
    /// A pure inherent op on a record, enum, or type.
    Method(MethodId),
    /// What a step makes. The call says the step makes it, and is a bool.
    Made(StepMade),
    /// An op no step makes, called on a value: its answer.
    Provided(Provided),
}

/// What a step makes, called: an effect, a served op, an op on a value
/// whose line reads `this` or writes, or a framed inherent op.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum StepMade {
    /// An effect.
    Effect(EffectId),
    /// A framed inherent op on a record, enum, or type.
    Method(MethodId),
    /// An op a flow carries from the component.
    Op(OpId),
    /// An op whose line reads `this` or writes, called on a value.
    Provided(Provided),
}

/// An op called on a value, as elaboration read it once: through the
/// definition of the provider the value's type names, or through the op's
/// rules, where the value's type is an interface or its provider leaves the op
/// unstated. The value is the call's first argument, and the op's input its
/// second where it takes one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum Provided {
    /// The provider's definition.
    Answer(AnswerId),
    /// The op's rules, which every provider's definition keeps.
    Contract(OpId),
}

/// What a call reads by its contract where no body computes its value: a
/// function with no body, a definition with none, or an op called on a value
/// whose provider no term says. A run gives what each call gives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum ReadBy {
    /// A function.
    Fn(FnId),
    /// A pure inherent op.
    Method(MethodId),
    /// A provider's definition of an op.
    Answer(AnswerId),
    /// An op called on a value of its interface.
    Op(OpId),
}

impl From<Callee> for Sym {
    fn from(of: Callee) -> Sym {
        todo!()
    }
}

impl From<StepMade> for Sym {
    fn from(of: StepMade) -> Sym {
        todo!()
    }
}

impl From<Provided> for Sym {
    fn from(of: Provided) -> Sym {
        todo!()
    }
}

impl From<ReadBy> for Sym {
    fn from(of: ReadBy) -> Sym {
        todo!()
    }
}

impl From<EffectId> for Callee {
    fn from(id: EffectId) -> Callee {
        todo!()
    }
}

impl From<OpId> for Callee {
    fn from(id: OpId) -> Callee {
        todo!()
    }
}

impl From<ValueCall> for Callee {
    fn from(of: ValueCall) -> Callee {
        todo!()
    }
}

impl From<Callable> for Callee {
    fn from(of: Callable) -> Callee {
        todo!()
    }
}

impl From<Doer> for Callee {
    fn from(of: Doer) -> Callee {
        todo!()
    }
}

impl From<Callable> for ReadBy {
    fn from(of: Callable) -> ReadBy {
        todo!()
    }
}

impl Callee {
    /// The direct call a function, effect or served op symbol names.
    #[must_use]
    pub fn of(sym: Sym) -> Option<Callee> {
        todo!()
    }

    /// The symbol of what is called.
    #[must_use]
    pub fn symbol(self) -> Sym {
        todo!()
    }

    /// The function called, where it is a direct function call.
    #[must_use]
    pub const fn fn_id(self) -> Option<FnId> {
        todo!()
    }

    /// What a value call reads by its contract, none for a step-making call or
    /// an unreadable op signature.
    #[must_use]
    pub fn read_by(self, sigs: Signatures<'_>) -> Option<ReadBy> {
        todo!()
    }

    /// How much of a run a call of it reads: a function's, or an op's no step
    /// makes called on a value, one state, as a function's call is; what a step
    /// makes the step.
    #[must_use]
    pub(crate) const fn depth(self) -> ReadDepth {
        todo!()
    }

    /// What a call of it gives a value of by one expression: a function, a pure
    /// inherent op, or a provider's definition, whether a step makes it or not.
    /// None for an effect, a framed inherent op, a served op or an op's rules.
    #[must_use]
    pub const fn callable(self) -> Option<Callable> {
        todo!()
    }

    /// Whether a step makes the call: of an effect, a framed inherent op, an op
    /// a flow carries, or an op on a value whose line reads `this` or writes.
    #[must_use]
    pub const fn makes_step(self) -> bool {
        todo!()
    }

    /// When `self` is a step-making call and `written` spells the output member
    /// it gives (`result` or `answer`), returns `Some(Ok((result_ty, named)))`
    /// where its signature gives one and `Some(Err(callee_sym))` otherwise.
    #[must_use]
    pub(crate) fn gave_member(
        self,
        written: &Name,
        sigs: Signatures<'_>,
    ) -> Option<Result<(TyId, Sym), Sym>> {
        todo!()
    }

    /// The effect called, where it is one.
    #[must_use]
    pub const fn effect(self) -> Option<EffectId> {
        todo!()
    }

    /// What a step's call of it runs, its frame, its `do` list and its rules: an
    /// effect, a framed inherent op, or the provider's definition of an op.
    #[must_use]
    pub const fn doer(self) -> Option<Doer> {
        todo!()
    }

    /// The op on a value called, whether a step makes the call or not.
    #[must_use]
    const fn on_value(self) -> Option<Provided> {
        todo!()
    }

    /// The op a step's call on a value calls, with the provider's definition
    /// where one states it; none where the call is no step's call on a value or
    /// the op's line did not read.
    #[must_use]
    pub fn stepped_on_value(self, sigs: Signatures<'_>) -> Option<(OpId, Option<AnswerId>)> {
        todo!()
    }

    /// The op a flow carries from the component that the call makes, waiting for another
    /// component's answer, where it is one.
    #[must_use]
    pub const fn served(self) -> Option<OpId> {
        todo!()
    }

    /// The declaration whose type parameters a call gives types: a function's,
    /// an effect's, an inherent op's, a provider's where a call on its value
    /// names its definition, or the interface's where one names the op alone.
    /// None for a served op.
    #[must_use]
    pub fn generic(self, symbols: &Symbols) -> Option<Generic> {
        todo!()
    }

    /// The routine whose body a call of it runs: a function's, an effect's, an
    /// inherent op's, or the definition a call on a provider's value names.
    #[must_use]
    pub const fn body(self) -> Option<Routine> {
        todo!()
    }

    /// What the function, the effect or the op called states.
    ///
    /// # Errors
    /// The error of its own line, which did not read.
    pub fn sig(self, sigs: Signatures<'_>) -> Result<CalleeSig<'_>, &Reported> {
        todo!()
    }

    /// What a call gives its callee, in order: an op called on a value its
    /// value and its inputs, a served op nothing, any other call each parameter.
    ///
    /// # Errors
    /// The error of the callee's own line, which did not read.
    pub fn passes(self, sigs: Signatures<'_>) -> Result<Box<[Passed]>, &Reported> {
        todo!()
    }
}

/// What one argument of a call gives its callee: a parameter, the value an op
/// is called on, or one of the op's inputs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Passed {
    /// A parameter of a function or an effect.
    Param(ParamId),
    /// The value an op is called on.
    Answering,
    /// The `0`-based input parameter of an op.
    Input(usize),
}

impl StepMade {
    /// The symbol of what is called.
    #[must_use]
    pub(crate) fn symbol(self) -> Sym {
        todo!()
    }

    #[must_use]
    const fn gives(self) -> FormLocal {
        todo!()
    }

    fn named(self, sigs: Signatures<'_>) -> Result<Sym, &Reported> {
        todo!()
    }
}

impl Provided {
    /// The provider's definition, where one states the op.
    #[must_use]
    pub const fn answer(self) -> Option<AnswerId> {
        todo!()
    }

    /// The symbol of the definition or op.
    #[must_use]
    pub fn symbol(self) -> Sym {
        todo!()
    }

    /// What a call of it is: a call the step makes where a step makes its op,
    /// and its answer otherwise.
    #[must_use]
    pub const fn callee(self, made: bool) -> Callee {
        todo!()
    }

    /// The call of `op` read through the definition `answer` where the provider
    /// states one, and else through the op's rules.
    #[must_use]
    pub const fn through(op: OpId, answer: Option<AnswerId>) -> Provided {
        todo!()
    }

    /// Each call the symbol `sym` names: a function's, an effect's and a served
    /// op's by [`Group::of`], an op's on a value of its interface too, and a
    /// definition's. None for a symbol no call names.
    #[must_use]
    pub fn calls(sym: Sym, sigs: Signatures<'_>) -> Vec<Callee> {
        todo!()
    }

    /// The op called.
    ///
    /// # Errors
    /// The definition's name named no op.
    pub fn op(self, sigs: Signatures<'_>) -> Result<OpId, &Reported> {
        todo!()
    }
}

impl ReadBy {
    /// The function, where it is one.
    #[must_use]
    pub const fn fn_id(self) -> Option<FnId> {
        todo!()
    }

    /// The function, inherent op or definition, none for an op called on a
    /// value of its interface.
    #[must_use]
    pub const fn callable(self) -> Option<Callable> {
        todo!()
    }

    /// The symbol of the function, inherent op, definition or op.
    #[must_use]
    pub fn symbol(self) -> Sym {
        todo!()
    }

    /// The call it is, as a message names it.
    #[must_use]
    pub const fn callee(self) -> Callee {
        todo!()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SigOf<'a> {
    /// A function's or an effect's parameters and result.
    Fn(&'a FnSig),
    /// An inherent op's parameters and result.
    Method(&'a MethodSig),
    /// An op's input and result.
    Op(&'a OpSig),
}

/// What is called states, by its shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CalleeSig<'a>(SigOf<'a>);

impl<'a> CalleeSig<'a> {
    /// A function's, effect's, or inherent op's parameters; none of an interface
    /// op's, whose input no parameter names.
    #[must_use]
    fn params(self) -> &'a [ParamId] {
        todo!()
    }

    /// How many arguments a call gives: a parameter's each, or an op's inputs.
    #[must_use]
    pub fn arity(self) -> usize {
        todo!()
    }

    /// The type of each value a call takes, in order: each parameter's whose
    /// type reads, or each of an op's inputs.
    #[must_use]
    pub fn takes(self, sigs: Signatures<'_>) -> Vec<TyId> {
        todo!()
    }

    /// The type a call gives, where it gives one.
    #[must_use]
    pub fn gives(self) -> Option<TyId> {
        todo!()
    }
}
