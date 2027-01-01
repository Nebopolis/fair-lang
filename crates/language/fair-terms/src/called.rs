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
        of.symbol()
    }
}

impl From<StepMade> for Sym {
    fn from(of: StepMade) -> Sym {
        of.symbol()
    }
}

impl From<Provided> for Sym {
    fn from(of: Provided) -> Sym {
        of.symbol()
    }
}

impl From<ReadBy> for Sym {
    fn from(of: ReadBy) -> Sym {
        of.symbol()
    }
}

impl From<EffectId> for Callee {
    fn from(id: EffectId) -> Callee {
        Callee::Made(StepMade::Effect(id))
    }
}

impl From<OpId> for Callee {
    fn from(id: OpId) -> Callee {
        Callee::Made(StepMade::Op(id))
    }
}

impl From<ValueCall> for Callee {
    fn from(of: ValueCall) -> Callee {
        match of {
            ValueCall::Fn(of) => Callee::Fn(of),
            ValueCall::Effect(of) => Callee::from(of),
            ValueCall::Op(of) => Callee::from(of),
            ValueCall::Method(of) => Callee::Method(of),
        }
    }
}

impl From<Callable> for Callee {
    fn from(of: Callable) -> Callee {
        match of {
            Callable::Fn(of) => Callee::Fn(of),
            Callable::Method(of) => Callee::Method(of),
            Callable::Answer(of) => Callee::Provided(Provided::Answer(of)),
        }
    }
}

impl From<Doer> for Callee {
    fn from(of: Doer) -> Callee {
        match of {
            Doer::Effect(of) => Callee::from(of),
            Doer::Method(of) => Callee::Made(StepMade::Method(of)),
            Doer::Answer(of) => Callee::Made(StepMade::Provided(Provided::Answer(of))),
        }
    }
}

impl From<Callable> for ReadBy {
    fn from(of: Callable) -> ReadBy {
        match of {
            Callable::Fn(of) => ReadBy::Fn(of),
            Callable::Method(of) => ReadBy::Method(of),
            Callable::Answer(of) => ReadBy::Answer(of),
        }
    }
}

/// Why a step-making call gives no single value for `.result` or `.answer`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GaveMiss {
    /// The declaration gives no result.
    None(Sym),
    /// The op answers a stream, which has no single value.
    Stream(Sym),
}

impl Callee {
    /// The direct call a function, effect or served op symbol names.
    #[must_use]
    pub fn of(sym: Sym) -> Option<Callee> {
        ValueCall::of(sym).map(Callee::from)
    }

    /// The symbol of what is called.
    #[must_use]
    pub fn symbol(self) -> Sym {
        match self {
            Callee::Fn(of) => of.symbol(),
            Callee::Method(of) => of.symbol(),
            Callee::Made(made) => made.symbol(),
            Callee::Provided(provided) => provided.symbol(),
        }
    }

    /// The function called, where it is a direct function call.
    #[must_use]
    pub const fn fn_id(self) -> Option<FnId> {
        match self {
            Callee::Fn(of) => Some(of),
            Callee::Method(_) | Callee::Made(_) | Callee::Provided(_) => None,
        }
    }

    /// What a value call reads by its contract, none for a step-making call or
    /// an unreadable op signature.
    #[must_use]
    pub fn read_by(self, sigs: Signatures<'_>) -> Option<ReadBy> {
        match self {
            Callee::Fn(of) => Some(ReadBy::Fn(of)),
            Callee::Method(of) => Some(ReadBy::Method(of)),
            Callee::Provided(provided) => match provided.answer() {
                Some(answer) => Some(ReadBy::Answer(answer)),
                None => provided.op(sigs).ok().map(ReadBy::Op),
            },
            Callee::Made(_) => None,
        }
    }

    /// How much of a run a call of it reads: a function's, or an op's no step
    /// makes called on a value, one state, as a function's call is; what a step
    /// makes the step.
    #[must_use]
    pub(crate) const fn depth(self) -> ReadDepth {
        match self {
            Callee::Fn(_) | Callee::Method(_) | Callee::Provided(_) => ReadDepth::State,
            Callee::Made(_) => ReadDepth::Step,
        }
    }

    /// What a call of it gives a value of by one expression: a function, a pure
    /// inherent op, or a provider's definition, whether a step makes it or not.
    /// None for an effect, a framed inherent op, a served op or an op's rules.
    #[must_use]
    pub const fn callable(self) -> Option<Callable> {
        match self {
            Callee::Fn(of) => Some(Callable::Fn(of)),
            Callee::Method(of) => Some(Callable::Method(of)),
            Callee::Provided(Provided::Answer(of))
            | Callee::Made(StepMade::Provided(Provided::Answer(of))) => Some(Callable::Answer(of)),
            Callee::Made(
                StepMade::Effect(_)
                | StepMade::Method(_)
                | StepMade::Op(_)
                | StepMade::Provided(Provided::Contract(_)),
            )
            | Callee::Provided(Provided::Contract(_)) => None,
        }
    }

    /// Whether a step makes the call: of an effect, a framed inherent op, an op
    /// a flow carries, or an op on a value whose line reads `this` or writes.
    #[must_use]
    pub const fn makes_step(self) -> bool {
        match self {
            Callee::Made(_) => true,
            Callee::Fn(_) | Callee::Method(_) | Callee::Provided(_) => false,
        }
    }

    /// When `self` is a step-making call and `written` spells the output member
    /// it gives (`result` or `answer`), returns `Some(Ok((result_ty, named)))`
    /// where its signature gives one single value, and `Some(Err(why))` otherwise.
    #[must_use]
    pub(crate) fn gave_member(
        self,
        written: &Name,
        sigs: Signatures<'_>,
    ) -> Option<Result<(TyId, Sym), GaveMiss>> {
        let Callee::Made(made) = self else {
            return None;
        };
        if written.as_str() != <&str>::from(made.gives()) {
            return None;
        }
        let named = made.named(sigs).ok();
        let sig = self.sig(sigs).ok();
        if sig.is_some_and(CalleeSig::gives_stream) {
            return Some(Err(GaveMiss::Stream(self.symbol())));
        }
        let result = sig.and_then(CalleeSig::gives);
        Some(
            result
                .zip(named)
                .ok_or_else(|| GaveMiss::None(self.symbol())),
        )
    }

    /// The effect called, where it is one.
    #[must_use]
    pub const fn effect(self) -> Option<EffectId> {
        match self {
            Callee::Made(StepMade::Effect(of)) => Some(of),
            Callee::Made(StepMade::Method(_) | StepMade::Op(_) | StepMade::Provided(_))
            | Callee::Fn(_)
            | Callee::Method(_)
            | Callee::Provided(_) => None,
        }
    }

    /// What a step's call of it runs, its frame, its `do` list and its rules: an
    /// effect, a framed inherent op, or the provider's definition of an op.
    #[must_use]
    pub const fn doer(self) -> Option<Doer> {
        match self {
            Callee::Made(StepMade::Effect(of)) => Some(Doer::Effect(of)),
            Callee::Made(StepMade::Method(of)) => Some(Doer::Method(of)),
            Callee::Made(StepMade::Provided(Provided::Answer(of))) => Some(Doer::Answer(of)),
            Callee::Made(StepMade::Op(_) | StepMade::Provided(Provided::Contract(_)))
            | Callee::Fn(_)
            | Callee::Method(_)
            | Callee::Provided(_) => None,
        }
    }

    /// The op on a value called, whether a step makes the call or not.
    #[must_use]
    const fn on_value(self) -> Option<Provided> {
        match self {
            Callee::Provided(provided) | Callee::Made(StepMade::Provided(provided)) => {
                Some(provided)
            }
            Callee::Made(StepMade::Effect(_) | StepMade::Method(_) | StepMade::Op(_))
            | Callee::Fn(_)
            | Callee::Method(_) => None,
        }
    }

    /// The op called on a value whose provider no term says, whether a step
    /// makes the call or not.
    #[must_use]
    pub const fn of_any_provider(self) -> Option<OpId> {
        match self.on_value() {
            Some(Provided::Contract(op)) => Some(op),
            Some(Provided::Answer(_)) | None => None,
        }
    }

    /// The op a step's call on a value calls, with the provider's definition
    /// where one states it; none where the call is no step's call on a value or
    /// the op's line did not read.
    #[must_use]
    pub fn stepped_on_value(self, sigs: Signatures<'_>) -> Option<(OpId, Option<AnswerId>)> {
        match self {
            Callee::Made(StepMade::Provided(provided)) => {
                Some((provided.op(sigs).ok()?, provided.answer()))
            }
            Callee::Made(StepMade::Effect(_) | StepMade::Method(_) | StepMade::Op(_))
            | Callee::Fn(_)
            | Callee::Method(_)
            | Callee::Provided(_) => None,
        }
    }

    /// The op a flow carries from the component that the call makes, waiting for another
    /// component's answer, where it is one.
    #[must_use]
    pub const fn served(self) -> Option<OpId> {
        match self {
            Callee::Made(StepMade::Op(op)) => Some(op),
            Callee::Made(StepMade::Effect(_) | StepMade::Method(_) | StepMade::Provided(_))
            | Callee::Fn(_)
            | Callee::Method(_)
            | Callee::Provided(_) => None,
        }
    }

    /// The declaration whose type parameters a call gives types: a function's,
    /// an effect's, an inherent op's, a provider's where a call on its value
    /// names its definition, or the interface's where one names the op alone.
    /// None for a served op.
    #[must_use]
    pub fn generic(self, symbols: &Symbols) -> Option<Generic> {
        match self {
            Callee::Fn(of) => Some(Generic::Fn(of)),
            Callee::Method(of) | Callee::Made(StepMade::Method(of)) => Some(Generic::Method(of)),
            Callee::Made(StepMade::Effect(of)) => Some(Generic::Effect(of)),
            Callee::Provided(Provided::Answer(of))
            | Callee::Made(StepMade::Provided(Provided::Answer(of))) => Some(Generic::Answer(of)),
            Callee::Provided(Provided::Contract(op))
            | Callee::Made(StepMade::Provided(Provided::Contract(op))) => {
                Some(Generic::Interface(symbols.owner(op)))
            }
            Callee::Made(StepMade::Op(_)) => None,
        }
    }

    /// The routine whose body a call of it runs: a function's, an effect's, an
    /// inherent op's, or the definition a call on a provider's value names.
    #[must_use]
    pub const fn body(self) -> Option<Routine> {
        match self {
            Callee::Fn(of) => Some(Routine::Fn(of)),
            Callee::Method(of) | Callee::Made(StepMade::Method(of)) => Some(Routine::Method(of)),
            Callee::Made(StepMade::Effect(of)) => Some(Routine::Effect(of)),
            Callee::Provided(Provided::Answer(of))
            | Callee::Made(StepMade::Provided(Provided::Answer(of))) => Some(Routine::Answer(of)),
            Callee::Made(StepMade::Op(_) | StepMade::Provided(Provided::Contract(_)))
            | Callee::Provided(Provided::Contract(_)) => None,
        }
    }

    /// What the function, the effect or the op called states.
    ///
    /// # Errors
    /// The error of its own line, which did not read.
    pub fn sig(self, sigs: Signatures<'_>) -> Result<CalleeSig<'_>, &Reported> {
        Ok(CalleeSig(match self {
            Callee::Fn(id) => SigOf::Fn(sigs.of(id)?),
            Callee::Method(id) | Callee::Made(StepMade::Method(id)) => SigOf::Method(sigs.of(id)?),
            Callee::Made(StepMade::Effect(id)) => SigOf::Fn(sigs.of(id)?),
            Callee::Made(StepMade::Op(id)) => SigOf::Op(sigs.of(id)?),
            Callee::Provided(provided) | Callee::Made(StepMade::Provided(provided)) => {
                SigOf::Op(sigs.of(provided.op(sigs)?)?)
            }
        }))
    }

    /// What a call gives its callee, in order: the value an op is called on,
    /// where it is called on one, then each of the op's inputs, or any other
    /// callee's parameters.
    ///
    /// # Errors
    /// The error of the callee's own line, which did not read.
    pub fn passes(self, sigs: Signatures<'_>) -> Result<Box<[Passed]>, &Reported> {
        let sig = self.sig(sigs)?;
        let value = self.on_value().map(|_| Passed::Answering);
        Ok(value.into_iter().chain(sig.passes()).collect())
    }
}

/// What one argument of a call gives its callee: a parameter, the value an op
/// is called on, or one of the op's inputs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
        match self {
            StepMade::Effect(of) => of.symbol(),
            StepMade::Method(of) => of.symbol(),
            StepMade::Op(of) => of.symbol(),
            StepMade::Provided(provided) => provided.symbol(),
        }
    }

    #[must_use]
    const fn gives(self) -> FormLocal {
        match self {
            StepMade::Effect(_) | StepMade::Method(_) => FormLocal::Result,
            StepMade::Op(_) | StepMade::Provided(_) => FormLocal::Answer,
        }
    }

    fn named(self, sigs: Signatures<'_>) -> Result<Sym, &Reported> {
        match self {
            StepMade::Effect(effect) => Ok(effect.symbol()),
            StepMade::Method(method) => Ok(method.symbol()),
            StepMade::Op(op) => Ok(op.symbol()),
            StepMade::Provided(provided) => provided.op(sigs).map(Group::symbol),
        }
    }
}

impl Provided {
    /// The provider's definition, where one states the op.
    #[must_use]
    pub const fn answer(self) -> Option<AnswerId> {
        match self {
            Provided::Answer(of) => Some(of),
            Provided::Contract(_) => None,
        }
    }

    /// The symbol of the definition or op.
    #[must_use]
    pub fn symbol(self) -> Sym {
        match self {
            Provided::Answer(of) => of.symbol(),
            Provided::Contract(of) => of.symbol(),
        }
    }

    /// What a call of it is: a call the step makes where a step makes its op,
    /// and its answer otherwise.
    #[must_use]
    pub const fn callee(self, made: bool) -> Callee {
        if made {
            Callee::Made(StepMade::Provided(self))
        } else {
            Callee::Provided(self)
        }
    }

    /// The call of `op` read through the definition `answer` where the provider
    /// states one, and else through the op's rules.
    #[must_use]
    pub const fn through(op: OpId, answer: Option<AnswerId>) -> Provided {
        match answer {
            Some(answer) => Provided::Answer(answer),
            None => Provided::Contract(op),
        }
    }

    /// Each call the symbol `sym` names: a function's, an effect's and a served
    /// op's by [`Group::of`], an op's on a value of its interface too, and a
    /// definition's. None for a symbol no call names.
    #[must_use]
    pub fn calls(sym: Sym, sigs: Signatures<'_>) -> Vec<Callee> {
        let made = |op: OpId| sigs.of(op).is_ok_and(OpSig::made);
        if let Some(answer) = AnswerId::of(sym) {
            return sigs.of(answer).map_or_else(
                |_| Vec::new(),
                |sig| vec![Provided::Answer(answer).callee(made(sig.op))],
            );
        }
        if let Some(method) = MethodId::of(sym) {
            let callee = if sigs.of(method).is_ok_and(|sig| sig.framed) {
                Callee::Made(StepMade::Method(method))
            } else {
                Callee::Method(method)
            };
            return vec![callee];
        }
        let mut each: Vec<Callee> = Callee::of(sym).into_iter().collect();
        if let Some(op) = OpId::of(sym) {
            each.push(Provided::Contract(op).callee(made(op)));
        }
        each
    }

    /// The op called.
    ///
    /// # Errors
    /// The definition's name named no op.
    pub fn op(self, sigs: Signatures<'_>) -> Result<OpId, &Reported> {
        match self {
            Provided::Answer(answer) => Ok(sigs.of(answer)?.op),
            Provided::Contract(op) => Ok(op),
        }
    }
}

impl ReadBy {
    /// The function, where it is one.
    #[must_use]
    pub const fn fn_id(self) -> Option<FnId> {
        match self {
            ReadBy::Fn(of) => Some(of),
            ReadBy::Method(_) | ReadBy::Answer(_) | ReadBy::Op(_) => None,
        }
    }

    /// The function, inherent op or definition, none for an op called on a
    /// value of its interface.
    #[must_use]
    pub const fn callable(self) -> Option<Callable> {
        match self {
            ReadBy::Fn(of) => Some(Callable::Fn(of)),
            ReadBy::Method(of) => Some(Callable::Method(of)),
            ReadBy::Answer(of) => Some(Callable::Answer(of)),
            ReadBy::Op(_) => None,
        }
    }

    /// The symbol of the function, inherent op, definition or op.
    #[must_use]
    pub fn symbol(self) -> Sym {
        match self {
            ReadBy::Fn(of) => of.symbol(),
            ReadBy::Method(of) => of.symbol(),
            ReadBy::Answer(of) => of.symbol(),
            ReadBy::Op(of) => of.symbol(),
        }
    }

    /// The call it is, as a message names it.
    #[must_use]
    pub const fn callee(self) -> Callee {
        match self {
            ReadBy::Fn(of) => Callee::Fn(of),
            ReadBy::Method(of) => Callee::Method(of),
            ReadBy::Answer(of) => Callee::Provided(Provided::Answer(of)),
            ReadBy::Op(of) => Callee::Provided(Provided::Contract(of)),
        }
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

impl CalleeSig<'_> {
    /// What each argument written in a call's parentheses gives, in order: a
    /// function's, effect's or inherent op's parameters, or an op's inputs.
    fn passes(self) -> Vec<Passed> {
        let params = match self.0 {
            SigOf::Fn(sig) => &sig.params,
            SigOf::Method(sig) => &sig.params,
            SigOf::Op(sig) => return (0..sig.inputs.len()).map(Passed::Input).collect(),
        };
        params.iter().copied().map(Passed::Param).collect()
    }

    /// How many arguments a call gives: a parameter's each, or an op's inputs.
    #[must_use]
    pub fn arity(self) -> usize {
        match self.0 {
            SigOf::Fn(sig) => sig.params.len(),
            SigOf::Method(sig) => sig.params.len(),
            SigOf::Op(sig) => sig.inputs.len(),
        }
    }

    /// The type of each value a call takes, in order: each parameter's whose
    /// type reads, or each of an op's inputs.
    #[must_use]
    pub fn takes(self, sigs: Signatures<'_>) -> Vec<TyId> {
        match self.0 {
            SigOf::Fn(sig) => (sig.params.iter())
                .filter_map(|param| sigs.of(*param).ok().copied())
                .collect(),
            SigOf::Method(sig) => (sig.params.iter())
                .filter_map(|param| sigs.of(*param).ok().copied())
                .collect(),
            SigOf::Op(sig) => sig.inputs.iter().map(|input| input.value.ty).collect(),
        }
    }

    /// The type a call gives, where it gives one.
    #[must_use]
    pub fn gives(self) -> Option<TyId> {
        match self.0 {
            SigOf::Fn(sig) => sig.result,
            SigOf::Method(sig) => sig.result,
            SigOf::Op(sig) => sig.result.as_ref().map(|result| result.ty),
        }
    }

    /// Whether a call answers a stream rather than a single value.
    #[must_use]
    pub fn gives_stream(self) -> bool {
        match self.0 {
            SigOf::Fn(_) | SigOf::Method(_) => false,
            SigOf::Op(sig) => sig.result.is_some_and(fair_types::OpValue::is_stream),
        }
    }
}
