//! Calls: a function read by its body or by its contract, a native the
//! domain has a theory of, a definition or an op on a provider's value,
//! and the calls a step makes. The session's call memo holds every call's
//! value, read by its body or by its contract, so a readback reads it.

use std::cell::RefCell;
use std::rc::Rc;

use fair_syntax::NodeRef;

use crate::eval::{DesignStated, Evaluator, FRAMES};
use crate::library::NativeCall;
use fair_names::symbols::{
    AnswerId, Callable, Doer, FnId, Generic, Group as _, OfHolder as _, OpId, RuleId, Sym, ValueId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::model::place::{Part, Root};
use fair_sema::std_items::GivenFn;
use fair_sema::std_items::role::{CoreNative, HistoryFn};
use fair_sema::term::Contract;
use fair_terms::{Callee, Form, LocalRef, Op, Provided, ReadBy, TermRef};
use fair_types::kind::{Ty, TyId};
use fair_types::provide::Provisions;

use super::atom::{Atom, AtomOf};
use super::fold::{self, Fold};
use super::forms::{UndecidedBounds, undecided_limits};
use super::gave::OfCall;
use super::interpreted::{Computed, Kept, KnownAs, Once};
use fair_value::{EvalValue, Evaluated, Interim, NoValue, ProvidedValue, Value, ValueOf};

use super::handles::{AtTypes, CallAt, Calling, CallingOf, Given, GivenOf, ProvidedAt, Why};
use super::laws::{Defined, Head, Injection, Moments};
use super::machine::opened_rule;
use super::readback::{Pin, Unstated};
use super::session::{
    BoundLocals, Inlined, Inlining, Interpreting, Keeps, LocalBound, MadeAt, MadeFunc, MadeRead,
    Meaning, Meant, Opens, Provider, ReadAt, Session, StatedOf, StepGiven, Truthful,
};
use super::theory::{Sorts, Theory, World};
use super::truths::{self, Reach, is_known};

/// Bound parameter/argument bundle passed into `call_body_or_contract`.
struct CallBinding<'a, 'm, W: World<'m>> {
    args: &'a Passed<'m, W>,
    values: &'a [W::Value],
    bound: &'a BoundLocals<'m, W>,
}

/// A call read by its contract alone, with its value, which a readback
/// reads for the call.
pub(super) struct Applied<'m, W: super::theory::Theory<'m>> {
    /// What is called, at the types at which a call of it may give the value.
    pub(super) gives_at: AtTypes<ReadBy>,
    pub(super) calling_of: CallingOf,
    pub(super) at: NodeRef,
    pub(super) args: Vec<Meant<'m, W>>,
    pub(super) value: W::Value,
}

/// The arguments of a call, each with its term and what it means.
pub(super) type Passed<'m, W> = Vec<(TermRef<'m>, Meant<'m, W>)>;

/// The type of each input a call's line states, with what the call passes for it.
type Inputs<'a, 'm, W> = Vec<(TyId, &'a Meant<'m, W>)>;

/// A value of the domain, with its sort.
type Sorted<'m, W> = (<W as Theory<'m>>::Value, <W as Sorts<'m>>::Sort);

/// A call the goal read: its term, what it invokes and its arguments' terms.
#[derive(Clone)]
pub(super) struct CallRead<'m> {
    t: TermRef<'m>,
    target: CallTarget,
    of: Callable,
    args: Vec<TermRef<'m>>,
}

/// What a call-like term invokes: a function or definition, or a computed
/// operation.
#[derive(Clone, Copy)]
pub(super) enum CallTarget {
    Callable(Callable),
    Computed(Op),
}

/// What a known call resolves to: a direct native/op meaning, or a sound
/// non-undecided body's parameters and root.
enum KnownTarget<'m, W: Theory<'m>> {
    Direct(Meaning<'m, W>),
    Body(Box<[LocalRef<'m>]>, TermRef<'m>),
}

/// The interface that states `op`, whose type parameters a call of it gives.
pub(super) fn interface_of(model: &Modelled, op: OpId) -> Generic {
    Generic::Interface(model.signed().names().symbols().owner(op))
}

/// The call of `callee` as the domain names it: a function, a
/// definition or an op by what reads it, and a step's call by what it calls.
pub(super) fn calling_of(model: &Modelled, callee: AtTypes<Callee>) -> Calling<'_> {
    let of = (callee.of)
        .read_by(model.signed().sigs())
        .map_or(CallingOf::Step(callee), |of| {
            CallingOf::By(AtTypes::any(of))
        });
    Calling::new(of, model)
}

/// The values the known arguments `known` leave as.
fn leave_all(known: &[Value]) -> Result<Vec<EvalValue>, NoValue> {
    known.iter().cloned().map(Value::leave).collect()
}

/// A known evaluation `value` as the meaning of a term of `ty`.
fn evaluated_meaning<'m, W: Theory<'m>>(value: Evaluated, ty: TyId) -> Meaning<'m, W> {
    match value {
        Ok(value) => Ok(Meant::known(Interim::from(value), ty)),
        Err(why) => Err(Why::from(why)),
    }
}

/// Each of `params` bound to the argument written at its place, with
/// evaluation cost stripped once the call accounts for its arguments.
pub(super) fn bound_to<'m, W: Theory<'m>>(
    params: &[LocalRef<'m>],
    args: &Passed<'m, W>,
    w: &mut W,
) -> BoundLocals<'m, W> {
    (params.iter().zip(args))
        .map(|(local, (_, arg))| (*local, LocalBound::Value(arg.clone().bound_in(w))))
        .collect()
}

/// The locals of the rule `contract` of a function or a definition where a
/// call gives it `args` and gives `value`.
pub(super) fn called_bounds<'m, W: Theory<'m>>(
    contract: Contract<'m>,
    args: impl IntoIterator<Item = Meant<'m, W>>,
    value: &Meant<'m, W>,
) -> BoundLocals<'m, W> {
    let given = contract.params().into_iter().zip(args);
    let result = contract.result().map(|result| (result, value.clone()));
    (given.chain(result))
        .map(|(local, is)| (local, LocalBound::Value(is)))
        .collect()
}

/// Each of `args` as a call reads it, with its domain value of `values`.
fn args_as_read<'m, W: Theory<'m>>(
    values: &[W::Value],
    args: &Passed<'m, W>,
) -> Vec<ReadAt<'m, W>> {
    (values.iter().zip(args))
        .map(|(value, (_, meant))| ReadAt {
            value: value.clone(),
            meant: meant.clone(),
        })
        .collect()
}

/// The values of `args`, where each is known.
fn known_args<'m, W: World<'m>>(args: &Passed<'m, W>) -> Option<Vec<EvalValue>> {
    let known: Option<Vec<Value>> = args.iter().map(|(_, arg)| arg.whole().cloned()).collect();
    leave_all(&known?).ok()
}

/// What one pin holds the value of a call to: that it is `same`, wherever the
/// pin `says` something of the call's arguments.
struct Held<T> {
    says: T,
    same: T,
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The call of `callee` at `args` of the term `t`.
    pub(super) fn call(
        &mut self,
        t: TermRef<'m>,
        callee: Callee,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        match callee {
            Callee::Fn(of) => self.call_target(t, CallTarget::Callable(Callable::Fn(of)), args, w),
            Callee::Method(of) => {
                self.call_target(t, CallTarget::Callable(Callable::Method(of)), args, w)
            }
            Callee::Provided(provided) => self.call_provided(t, provided, args, w),
            Callee::Made(_) => self.step_makes(t, callee, args, w),
        }
    }

    /// A call of a computed operation `op` at `args`, of the term `t`: where it is not computed
    /// at the type of its value, a call of the function by its contract.
    pub(super) fn computed(
        &mut self,
        t: TermRef<'m>,
        op: Op,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let model = self.model;
        let target = if op.computes_at(model.signed().types(), self.resolved(t.ty())) {
            CallTarget::Computed(op)
        } else {
            CallTarget::Callable(Callable::Fn(model.vocab().op_fn(op)))
        };
        self.call_target(t, target, args, w)
    }

    /// The meaning of `op` at the known `known`, of `ty`, called at `at`.
    fn computed_known(&self, op: Op, known: &[Value], ty: TyId, at: NodeRef) -> Meaning<'m, W> {
        let signed = self.model.signed();
        let of = (signed.types(), ty);
        let value = leave_all(known).and_then(|args| {
            if let Some(case) = &self.case {
                case.asked(op, &args);
            }
            op.value(&args, signed.names().symbols(), of, at)
        });
        evaluated_meaning(value, ty)
    }

    /// Gives the domain that `read`'s answer holds exactly where some call
    /// the step makes, of all it records now, has `read`'s arguments.
    pub(super) fn tie_made_read(&mut self, read: &MadeRead<'m, W>, w: &mut W) {
        let made: Vec<MadeAt<'m, W>> = (self.layers())
            .flat_map(|layer| layer.made.iter())
            .filter(|made| made.callee == read.callee)
            .cloned()
            .collect();
        let tied = made
            .iter()
            .map(|one| self.made_with(one, &read.args, read.at, w))
            .collect::<Result<Vec<_>, _>>()
            .map(|any| {
                let any = truths::any(any, w);
                w.iff(read.answer.clone(), any)
            });
        let given = Given::new(GivenOf::Built, None, self.model);
        self.assume(tied, given, w);
    }

    /// That the `do` list of `doer`, whose rule is read, makes a call of `callee`
    /// with `args` at any depth: each call it makes is recorded already. A call
    /// that the check reports the list to leave out is read as the rule says.
    fn list_makes(
        &mut self,
        doer: Doer,
        (callee, at): (Callee, NodeRef),
        args: &[Meant<'m, W>],
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let body = self.head().run.body();
        let made: Vec<MadeAt<'m, W>> = (self.layers())
            .flat_map(|layer| layer.made.iter())
            .filter(|made| made.callee == callee && made.site.run.is_within(body))
            .cloned()
            .collect();
        if made.is_empty() && self.model.is_unlisted(doer, at) {
            return Meant::answer_truth(w.truth_of(true), ty, w);
        }
        let mut any = Vec::with_capacity(made.len());
        for one in made {
            any.push(self.made_with(&one, args, at, w)?);
        }
        let any = truths::any(any, w);
        Meant::answer_truth(any, ty, w)
    }

    /// That the step makes `call` with `args`: it is taken, and each
    /// argument is the one it is made with. Of two values of types that do
    /// not meet, one is never the other.
    pub(super) fn made_with(
        &mut self,
        call: &MadeAt<'m, W>,
        args: &[Meant<'m, W>],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut all: Vec<W::Truth> = call.taken.iter().cloned().collect();
        for (arg, given) in args.iter().zip(&call.args) {
            let given = given.clone()?;
            let met = given.ty == arg.ty;
            match self.equal(arg.clone(), given, at, w) {
                Ok(same) => all.push(same),
                Err(_) if !met => return Ok(w.truth_of(false)),
                Err(why) => return Err(why),
            }
        }
        Ok(truths::all(all, w))
    }

    /// A provider's `value`, of `from`, read as its interface's, of `to`,
    /// through `provisions`; each definition it answers by is a law the
    /// goal is to be given.
    pub(super) fn provided_value(
        &mut self,
        value: Meant<'m, W>,
        provisions: &Provisions,
        (from, to): (TyId, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        // A refined type provides what the type under its refinements does.
        let from = (self.model.signed().types()).unrefined(self.resolved(from));
        let through = Injection {
            from,
            to: self.resolved(to),
        };
        let read_at = self.provider_at(from, provisions)?;
        if let Some(known) = value.whole() {
            let provided = Value::Provided(ProvidedValue {
                through: provisions.clone(),
                at: read_at.ty,
                value: Box::new(known.clone()),
            });
            return Ok(Meant::known(Interim::Whole(provided), through.to));
        }
        let (from_sort, to_sort) = (self.sort_of(through.from, w)?, self.sort_of(through.to, w)?);
        let inner = self.value(value.clone(), w)?;
        let injected = w.provide(inner, &from_sort, &to_sort, read_at);
        let model = self.model;
        let symbols = model.signed().names().symbols();
        for answer in provisions.answers(symbols) {
            if model.bodies().sound(Callable::Answer(answer)).is_some() {
                self.ask_through(answer, through);
            }
        }
        let is_unending = |one| self.within.laws().is_unending(Callable::Answer(one));
        let is_new = || self.memo.providers.iter().all(|by| by.made != injected);
        let is_read = self.std_only().is_some() && provisions.answers(symbols).any(is_unending);
        if is_read && is_new() {
            self.memo.providers.push(Provider {
                made: injected.clone(),
                value: value.retyped(through.from),
                through: provisions.clone(),
            });
        }
        Meant::answer(injected, through.to, w)
    }

    /// Asks for the law that `answer` gives of its op on a value put in by `through`: at the
    /// moments the frame reads and at each that a call of the op is read at, where what the
    /// op gives rests on a place.
    fn ask_through(&mut self, answer: AnswerId, through: Injection) {
        let Ok(sig) = self.model.signed().sigs().of(answer) else {
            return;
        };
        let op = ReadBy::Op(sig.op);
        self.ask_law(Defined::Through(answer, through, self.placed_at(op)));
        let read_at: Vec<Moments> = (self.memo.funcs.iter())
            .filter_map(|made| made.of.op_at())
            .filter_map(|(of, moments)| (ReadBy::Op(of) == op).then_some(moments))
            .collect();
        for moments in read_at {
            self.ask_law(Defined::Through(answer, through, Some(moments)));
        }
    }

    /// Asks for each law that a definition of `op` gives of a value put in, at `moments`,
    /// which a call of the op is read at.
    fn ask_through_at(&mut self, op: OpId, moments: Moments) {
        let sigs = self.model.signed().sigs();
        let defines = |answer: AnswerId| sigs.of(answer).is_ok_and(|sig| sig.op == op);
        let put_in: Vec<Defined> = (self.memo.defines.iter())
            .filter_map(|law| match *law {
                Defined::Through(answer, through, _) if defines(answer) => {
                    Some(Defined::Through(answer, through, Some(moments)))
                }
                _ => None,
            })
            .collect();
        for law in put_in {
            self.ask_law(law);
        }
    }

    /// How a provider's value of `from` is read through `provisions`.
    ///
    /// # Errors
    /// A definition rests on a type parameter that a law holds at every sort of, so no type
    /// says what it gives.
    pub(super) fn provider_at(
        &self,
        from: TyId,
        provisions: &Provisions,
    ) -> Result<ProvidedAt, Why> {
        let signed = self.model.signed();
        let mut answers = provisions.answers(signed.names().symbols());
        let laws = self.within.laws();
        let rests = answers.any(|answer| laws.reads_its_types(Callable::Answer(answer)));
        let params = signed.types().ty(from).own_params();
        if rests && params.iter().any(|param| self.sort_is(*param).is_some()) {
            return Err(Why::from(NoValue::Unread(from)));
        }
        Ok(ProvidedAt {
            through: provisions.clone(),
            ty: rests.then_some(from),
        })
    }

    /// The function of the domain `of` is, at the types `takes` giving
    /// `gives`, made once.
    pub(super) fn func(
        &mut self,
        of: CallingOf,
        takes: &[TyId],
        gives: TyId,
        w: &mut W,
    ) -> Result<W::Func, Why> {
        if let Some(by) = of.read_by() {
            self.memo.applied.insert(by.symbol());
        }
        if let Some((op, moments)) = of.op_at() {
            self.ask_through_at(op, moments);
        }
        let takes: Vec<TyId> = takes.iter().map(|ty| self.resolved(*ty)).collect();
        let gives = self.resolved(gives);
        let generic = takes.iter().chain([&gives]).any(|ty| self.generic(*ty));
        let by = if generic { self.sorts_by() } else { None };
        let found = (self.memo.funcs.iter()).find(|made| {
            made.of == of && made.takes == takes && made.gives == gives && made.by == by
        });
        if let Some(made) = found {
            return Ok(made.func.clone());
        }
        let callee = self.call_callee(of, w);
        let mut sorts = Vec::with_capacity(takes.len());
        for ty in &takes {
            sorts.push(self.sort_of(*ty, w)?);
        }
        let result = self.sort_of(gives, w)?;
        let func = w.function(&callee, &sorts, &result);
        self.memo.funcs.push(MadeFunc {
            of,
            takes,
            gives,
            by,
            func: func.clone(),
        });
        Ok(func)
    }

    /// The family of functions of `of`, asked once. A domain that reads calls by law is told
    /// the line that states it too, so calls of it at two types are of one function where its
    /// value does not rest on them.
    fn call_callee(&mut self, of: CallingOf, w: &mut W) -> W::Callee {
        if let Some((_, callee)) = self.memo.callees.iter().find(|(one, _)| *one == of) {
            return callee.clone();
        }
        let calling = Calling::new(of, self.model);
        let is_computed = match of {
            CallingOf::Computed(_) => true,
            // What it gives of a known value may lead through more tests than its law states.
            CallingOf::Typed(ty) => self.model.tests_itself(ty),
            CallingOf::By(_) | CallingOf::ReadsAt(..) | CallingOf::Step(_) | CallingOf::Reflect => {
                false
            }
        };
        let callee = if is_computed {
            w.computed_callee(calling)
        } else {
            w.callee(calling)
        };
        self.memo.callees.push((of, callee.clone()));
        let stated = match of {
            CallingOf::Computed(by) => Some(by.of),
            _ => of.read_by().and_then(ReadBy::callable),
        };
        if let Some(stated) = stated.filter(|_| w.reads_by_law()) {
            self.line_given(of, stated, w);
        }
        callee
    }

    /// Notes a term of the form `head` some law has a trigger of, with its
    /// operands: its place, none where no law wants it.
    pub(super) fn meet(&mut self, head: Head, operands: Vec<W::Value>) -> Option<usize> {
        let wanted = self
            .std_only()
            .is_some_and(|std| self.within.laws().wants(head, std));
        if !wanted {
            return None;
        }
        self.memo.met.insert(head);
        let layer = self.innermost_mut();
        layer.seen.push(super::session::Triggered {
            head,
            operands,
            made: None,
        });
        Some(layer.seen.len() - 1)
    }

    /// The value the term noted at `seen` is.
    pub(super) fn met_as(&mut self, seen: Option<usize>, made: &Meant<'m, W>, w: &mut W) {
        let Some(at) = seen else {
            return;
        };
        let Ok(value) = self.value(made.clone(), w) else {
            return;
        };
        let met = self.innermost_mut().seen.get_mut(at);
        if let Some(met) = met {
            met.made = Some(value);
        }
    }

    /// The meaning of each argument of a call, with its term.
    pub(super) fn call_args(
        &mut self,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Result<Passed<'m, W>, Why> {
        let mut passed = Vec::with_capacity(args.len());
        for arg in args {
            passed.push((*arg, self.meant(*arg, w)?));
        }
        Ok(passed)
    }

    /// The domain's value of each argument.
    fn call_values(&mut self, args: &Passed<'m, W>, w: &mut W) -> Result<Vec<W::Value>, Why> {
        let mut values = Vec::with_capacity(args.len());
        for (_, arg) in args {
            values.push(self.value(arg.clone(), w)?);
        }
        Ok(values)
    }

    /// The domain's value of each argument, with its sort.
    pub(super) fn sorted_values(
        &mut self,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<Vec<Sorted<'m, W>>, Why> {
        let mut values = Vec::with_capacity(args.len());
        for (t, arg) in args {
            let sort = self.sort_of(t.ty(), w)?;
            values.push((self.value(arg.clone(), w)?, sort));
        }
        Ok(values)
    }

    /// A call of `target` of the term `t` at `args`: its value as
    /// [`Interpreting::called`] reads it, with each rule under it that holds
    /// at every call given of the call.
    fn call_target(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let lowered = self.call_args(args, w)?;
        if let Some(case) = &self.case {
            case.step(1);
        }
        let of = match target {
            CallTarget::Callable(of) => of,
            CallTarget::Computed(op) => Callable::Fn(self.model.vocab().op_fn(op)),
        };
        self.memo.called.entry(t.at()).or_insert_with(|| CallRead {
            t,
            target,
            of,
            args: args.to_vec(),
        });
        let value = self.call_at(t, (target, of), &lowered, w)?;
        // A call within a recursive SCC, where a rule under a member is asked
        // of every input, assumes the called member's checked rules at that
        // shorter input by simultaneous induction (including inside binders
        // like `each`, `sum`, and `∀`, where the domain scopes the assumption
        // to every member, though never inside a law).
        if !self.in_law()
            && !self.computes_at_case((of, t), &lowered, &value)
            && let (CallTarget::Callable(_), Some(inducting)) = (target, self.inducting.clone())
            && self.is_inductive_at(of, t)
        {
            let mut rules: Vec<RuleId> = self.model.inductive_rules(ReadBy::from(of)).collect();
            if of == inducting.of && !rules.contains(&inducting.rule) {
                rules.push(inducting.rule);
            }
            for sibling in rules {
                let holds =
                    self.call_rule(sibling, (Generic::from(of), t), &lowered, &value, None, w);
                let call = (ReadBy::from(of), t, &lowered);
                let Some((holds, _)) = self.where_taken(call, holds, w) else {
                    continue;
                };
                if holds.is_ok() {
                    self.uses_induction = true;
                }
                let given = Given::new(GivenOf::Inductive(sibling, t.at()), None, self.model);
                // The call is shown to be of a shorter input where it is reached.
                let around: Vec<usize> = self.reach.iter().map(|(nth, _)| *nth).collect();
                self.assume_where_reached(&around, holds, given, w);
            }
        }
        Ok(value)
    }

    /// The value of the call `t` of `target` (`of`) at `lowered`, with each
    /// rule under it that holds at every call given of the call.
    pub(super) fn call_at(
        &mut self,
        t: TermRef<'m>,
        (target, of): (CallTarget, Callable),
        lowered: &Passed<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let seen = match (self.std_only(), t.law_head()) {
            (Some(std), Some(head)) if self.within.laws().wants(head, std) => {
                let operands = self.call_values(lowered, w)?;
                self.meet(head, operands)
            }
            _ => None,
        };
        let (value, made) = self.called(t, target, of, lowered, w)?;
        self.met_as(seen, &made, w);
        if self.stands_in(of, t, lowered, &value, w) {
            return Ok(value);
        }
        // What a table gives is to meet the rules under each call in a law too.
        if !self.in_law() || self.case.as_ref().is_some_and(super::case::Case::fills) {
            self.call_under(of, t, lowered, &value, w);
        } else if self.case.is_none()
            && self.std_only().is_some()
            && !super::laws::gives_value(self.model.bodies(), of)
            && self.may_rest_on(ReadBy::from(of))
        {
            // Where its type is what is read now, only the law says what that asks here.
            let has_rules = self.model.promised(ReadBy::from(of)).next().is_some();
            if has_rules || !self.may_ask(t.ty()) {
                self.ask_law(Defined::Promised(self.at_types(of, Some(t))));
            }
        }
        Ok(value)
    }

    /// Whether the call `t` of `of` at `args` at a case computed `value` by the
    /// body of `of`, so nothing more need be given of it.
    fn computes_at_case(
        &self,
        (of, t): (Callable, TermRef<'m>),
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
    ) -> bool {
        let Some(case) = &self.case else {
            return false;
        };
        let read = self.read_at_types(ReadBy::from(of), Some(t));
        let given = known_args(args).is_some_and(|args| case.gave(read, args));
        !given && value.whole().is_some() && self.model.bodies().sound(of).is_some()
    }

    /// Whether the design says nothing of what a call of `of`, of the type
    /// `ty`, gives: it has no body, no rule and no mark of the world.
    fn says_nothing(&self, of: ReadBy, ty: TyId) -> bool {
        let laws = self.within.laws();
        of.callable().is_some_and(|callable| {
            matches!(self.model.bodies().open(callable), Ok(None))
                && !laws.observed(callable)
                && !laws.states(of)
        }) && self.model.promised(of).next().is_none()
            && self.says(ty).is_empty()
    }

    /// The value the case the goal is asked at gives the call `t` of `of`,
    /// which no body computes, at the known `args`: the same at each call
    /// of it there. None for a goal asked at none.
    fn given_at_case(
        &self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
    ) -> Option<Meaning<'m, W>> {
        let case = self.case.as_ref()?;
        if self.within.laws().reads_state(of) {
            return None;
        }
        // What the design says nothing of is a question it leaves open, and no value breaks a goal.
        if !case.seeks_holding() && self.says_nothing(of, t.ty()) {
            return None;
        }
        let ty = self.resolved(t.ty());
        let read = self.read_at_types(of, Some(t));
        let value = case.called(read, known_args(args)?, ty)?;
        Some(Ok(Meant::known(Interim::from(value), ty)))
    }

    /// What the run the goal is asked along gives the call `t` of `of`, where
    /// that says when an event came last: none anywhere else.
    fn given_in_run(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Option<Meaning<'m, W>> {
        let case = self.case.clone().filter(|_| self.in_run())?;
        let ReadBy::Fn(function) = of else {
            return None;
        };
        let GivenFn::History(asked) = self.model.vocab().given_fn(function)? else {
            return None;
        };
        let [event] = &known_args(args)?[..] else {
            return None;
        };
        let event = match event {
            ValueOf::Node(node) => node.declaration()?,
            _ => return None,
        };
        let (moment, _) = self.moments();
        let last = case.last(event, !moment.is_before())?;
        let ty = self.resolved(t.ty());
        let when = match asked {
            _ if last == EvalValue::None => last,
            HistoryFn::Last => last,
            HistoryFn::Since => {
                let now = self.model.root(self.model.vocab().now());
                let time = now.ty(self.model.signed().sigs(), None)?;
                let now = Atom::of(AtomOf::Held(now, moment));
                let now = self.atom(&now, time, t.at(), w).ok()?;
                let passed = now.whole()?.as_num()?.checked_sub(last.as_num()?);
                ValueOf::Num(passed.ok()?)
            }
        };
        Some(Ok(Meant::known(Interim::from(when), ty)))
    }

    /// What [`Session::in_place_of`] gives of the call `t` of `of`: none where rules would
    /// stand in place of its body and say nothing of such a call.
    fn in_place_at(&self, of: Callable, t: TermRef<'_>) -> Option<Vec<RuleId>> {
        let rules = self.in_place_of(of)?;
        let are_said = rules.is_empty() || self.is_stated_of(Generic::from(of), t).is_ok();
        are_said.then_some(rules)
    }

    /// Gives each rule that stands in place of what `of` is defined by, of the
    /// call `t` at `args` whose value is `value`: false where none does. Its own call of
    /// `of` is its application alone.
    fn stands_in(
        &mut self,
        of: Callable,
        t: TermRef<'m>,
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        w: &mut W,
    ) -> bool {
        let Some(rules) = self.in_place_at(of, t).filter(|rules| !rules.is_empty()) else {
            return false;
        };
        let callee = ReadBy::from(of);
        if self.std_only().is_some() && !self.gives_contract(callee) {
            for rule in rules {
                let holds =
                    self.call_rule(rule, (Generic::from(of), t), args, value, Some(callee), w);
                let given = Given::new(GivenOf::Law(Defined::Rule(rule)), None, self.model);
                self.assume_of_call((callee, t, args), holds, given, w);
            }
        }
        true
    }

    /// Gives each rule under `of` that holds at every call of it, of the
    /// call `t` at `args` whose value is `value`. Such a rule's own call of
    /// `of` is its application alone.
    fn call_under(
        &mut self,
        of: Callable,
        t: TermRef<'m>,
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        w: &mut W,
    ) {
        let callee = ReadBy::from(of);
        let given = self.gives_contract(callee) || self.reads_by_law(of, w);
        if given || self.std_only().is_none() || self.computes_at_case((of, t), args, value) {
            return;
        }
        let model = self.model;
        for (rule, kept) in model.promised(callee) {
            if !self.sees_rule(rule) {
                continue;
            }
            if kept.is_contract() && !self.may_rest_on(callee) {
                continue;
            }
            let of_given = if kept.is_contract() {
                GivenOf::Contract(callee, t.at())
            } else {
                GivenOf::Assumed(rule, callee, t.at())
            };
            let holds = self.call_rule(rule, (Generic::from(of), t), args, value, Some(callee), w);
            let given = Given::new(of_given, None, self.model);
            self.assume_of_call((callee, t, args), holds, given, w);
        }
        self.stated_at_case((callee, t), args);
    }

    /// Notes for the case that its contract was given of the call `t` of `of` at
    /// `args`, which is all the design states of it where no rule else does.
    fn stated_at_case(&self, (of, t): (ReadBy, TermRef<'m>), args: &Passed<'m, W>) {
        if let Some(case) = &self.case
            && !self.within.laws().states(of)
            && let Some(args) = known_args(args)
        {
            case.stated(self.read_at_types(of, Some(t)), args);
        }
    }

    /// The definition that answers `op` on `value`, a value of an interface, with the
    /// provider's value: of a known value, or of one the domain made where the definition
    /// leads to one that comes back to itself, whose calls the goal itself then holds.
    fn answered_by(&self, op: OpId, value: &Meant<'m, W>) -> Option<(AnswerId, Meant<'m, W>)> {
        let signed = self.model.signed();
        let answers = |through: &Provisions| {
            let mut answers = through.answers(signed.names().symbols());
            let answer = answers.find(|one| signed.sigs().of(*one).is_ok_and(|of| of.op == op))?;
            let body = self.model.bodies().sound(Callable::Answer(answer))?;
            Some((answer, body.params().first()?.ty()))
        };
        if let Some(Value::Provided(known)) = value.whole() {
            let (answer, ty) = answers(&known.through)?;
            let value = Interim::from((*known.value).clone());
            return Some((answer, Meant::known(value, known.at.unwrap_or(ty))));
        }
        let super::session::Repr::Value(made) = &value.held else {
            return None;
        };
        let by = self.memo.providers.iter().find(|one| one.made == *made)?;
        let (answer, _) = answers(&by.through)?;
        let is_unending = self.within.laws().is_unending(Callable::Answer(answer));
        is_unending.then(|| (answer, by.value.clone()))
    }

    /// A call of an op on a value of the term `t`: the definition it
    /// names, read as a function's call is, or the op on a value of its
    /// interface, which each rule of the op's contract holds of: a call of
    /// the definition [`Self::answered_by`] says, else an application.
    /// Such a rule's own call of the op is its application alone.
    fn call_provided(
        &mut self,
        t: TermRef<'m>,
        provided: Provided,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(answer) = provided.answer() {
            return self.call_target(t, CallTarget::Callable(Callable::Answer(answer)), args, w);
        }
        let op = provided
            .op(self.model.signed().sigs())
            .map_err(|why| Why::Error(why.clone()))?;
        let lowered = self.call_args(args, w)?;
        let callee = ReadBy::Op(op);
        let answered = (lowered.first()).and_then(|(_, first)| self.answered_by(op, first));
        let value = if let Some((answer, provider)) = answered {
            let (of, is_known) = (Callable::Answer(answer), provider.whole().is_some());
            let mut head = self.head().clone();
            head.answers = Some((answer, provider.ty));
            let mut passed = lowered.clone();
            passed[0].1 = provider;
            let (value, _) = self.reheaded(head, |session| {
                session.called(t, CallTarget::Callable(of), of, &passed, w)
            })?;
            if is_known {
                return Ok(value);
            }
            if self.may_rest_on(callee) {
                self.give_type((callee, t), &lowered, &value, w);
            }
            value
        } else {
            let values = self.call_values(&lowered, w)?;
            self.contract_applied(t, callee, &lowered, &values, w)?
        };
        let states = !self.gives_contract(callee) && self.may_rest_on(callee);
        if !self.in_law() && states && self.std_only().is_some() {
            let model = self.model;
            for (rule, _) in model.promised(callee) {
                let holds = self.call_rule_op((op, rule), t, &lowered, &value, Some(callee), w);
                let given = Given::new(GivenOf::Contract(callee, t.at()), None, self.model);
                self.assume_of_call((callee, t, &lowered), holds, given, w);
            }
            self.stated_at_case((callee, t), &lowered);
        }
        Ok(value)
    }

    /// What the rule `rule` on an op says of the call `t` on a value: the
    /// value put in for `this`, the input for `input` and the call's value
    /// for `answer`.
    fn call_rule_op(
        &mut self,
        (op, rule): (OpId, RuleId),
        t: TermRef<'m>,
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        gives: Option<ReadBy>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let model = self.model;
        let contract = opened_rule(model, rule)?;
        let ans = contract.answering();
        let mut bound: BoundLocals<'m, W> = Vec::new();
        let locals = std::iter::once(ans.this).chain(ans.inputs);
        for (local, (_, arg)) in locals.zip(args.iter()) {
            if let Some(local) = local {
                bound.push((local, LocalBound::Value(arg.clone())));
            }
        }
        bound.extend(
            ans.answer
                .map(|answer| (answer, LocalBound::Value(value.clone()))),
        );
        self.said_frame((interface_of(model, op), t), gives, bound, |s| {
            s.implied(contract, w)
        })
    }

    /// What the rule `rule` under a function or a definition, which holds
    /// at every call of it, says of the call `t` of `of` at `args` whose
    /// value is `value`.
    fn call_rule(
        &mut self,
        rule: RuleId,
        (of, t): (Generic, TermRef<'m>),
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        gives: Option<ReadBy>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let contract = opened_rule(self.model, rule)?;
        let bound = called_bounds(contract, args.iter().map(|(_, arg)| arg.clone()), value);
        self.said_frame((of, t), gives, bound, |s| s.implied(contract, w))
    }

    /// The value of a call of `target` (`of`) at `args`, with the term a law's
    /// trigger matches it by: the value the check computes, the domain's
    /// theory of the computed operation, its body with the arguments bound
    /// where it holds no hole and no error, and otherwise an application with
    /// its contract.
    fn called(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        of: Callable,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        let known = if w.reads_each_call(of) {
            Fold::Unfolded
        } else {
            self.called_known(t, target, args, w)
        };
        known.map(|meant| (meant.clone(), meant)).or_ask(|| {
            if let CallTarget::Computed(op) = target {
                let ty = self.resolved(t.ty());
                if op == Op::Under
                    && !w.reads_by_law()
                    && let Some(meant) = self.under_known_path(args, ty, t.at(), w)?
                {
                    return Ok((meant.clone(), meant));
                }
                if op == Op::SetOf
                    && let [(_, list)] = args.as_slice()
                    && let Some(parts) = list.listed()
                {
                    let sort = self.sort_of(ty, w)?;
                    let values: Vec<W::Value> =
                        parts.iter().map(|part| part.value.clone()).collect();
                    let meant = Meant::answer(w.set(&sort, values), ty, w)?;
                    return Ok((meant.clone(), meant));
                }
                if op == Op::Zip
                    && let Some(meant) = self.zipped(args, ty, w)?
                {
                    return Ok((meant.clone(), meant));
                }
                let values = self.call_values(args, w)?;
                let sort = self.sort_of(ty, w)?;
                // A number's text is read by what std states of it where bodies are left closed.
                let is_closed = op == Op::Decimal && self.leaves_some();
                if !is_closed && let Some(read) = by_theory(op, &values, &sort, w) {
                    // Few goals that read a text's characters rest on which they are.
                    if op == Op::Chars && w.holds_back() {
                        let applied = self.called_by_domain(t, of, args, w)?;
                        let value = self.value(applied.0.clone(), w)?;
                        w.hold_meaning(&value, &read, &sort);
                        return Ok(applied);
                    }
                    let meant = Meant::answer(read, ty, w)?;
                    return Ok((meant.clone(), meant));
                }
            }
            if !w.reads_each_call(of)
                && let Some(meant) = self.called_over_enum(t, target, of, args, w)?
            {
                return Ok((meant.clone(), meant));
            }
            self.called_by_domain(t, of, args, w)
        })
    }

    /// The pairs of the members of the two lists `args`, whatever each member
    /// is. None where the members of one are not told apart.
    fn zipped(
        &mut self,
        args: &Passed<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let [(_, left), (_, right)] = args.as_slice() else {
            return Ok(None);
        };
        let (Some(left), Some(right)) = (self.items_of(left)?, self.items_of(right)?) else {
            return Ok(None);
        };
        let pair = self.shape(ty)?.element();
        let pair = pair.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let pairs = left.into_iter().zip(right);
        let pairs = pairs.map(|(left, right)| self.tuple_made(pair, vec![left, right], w));
        let pairs = pairs.collect::<Result<Vec<_>, Why>>()?;
        self.list_made(ty, pairs, w).map(Some)
    }

    /// Each member of `list`, known or not. None where they are not told apart.
    fn items_of(&mut self, list: &Meant<'m, W>) -> Result<Option<Vec<Meant<'m, W>>>, Why> {
        if let Some(parts) = list.listed() {
            return Ok(Some(parts.iter().map(|part| part.meant.clone()).collect()));
        }
        let Some(known) = list.known_members() else {
            return Ok(None);
        };
        let element = self.shape(list.ty)?.element();
        let element = element.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let known = known.into_iter();
        let members = known.map(|one| Meant::known(Interim::Whole(one.clone()), element));
        Ok(Some(members.collect()))
    }

    /// Decides a call of a design-node function or defined function whose
    /// argument is a symbolic enum value coerced to `NAME`, by evaluating the
    /// call for each variant of that enum.
    fn called_over_enum(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        of: Callable,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let can_decide = match of {
            Callable::Fn(fn_id) if self.model.vocab().reads_model(fn_id) => true,
            _ => self.in_place_of(of).is_none() && self.model.bodies().sound(of).is_some(),
        };
        if !can_decide {
            return Ok(None);
        }
        let Some((idx, origin)) = args.iter().enumerate().find_map(|(i, (_, arg))| {
            arg.whole().is_none().then(|| {
                arg.origin
                    .enum_origin()
                    .map(|origin| (i, Rc::clone(origin)))
            })?
        }) else {
            return Ok(None);
        };
        let (enum_val, enum_ty) = (&origin.0, origin.1);
        let Ok(variants) = self.variants_of(enum_ty) else {
            return Ok(None);
        };
        if variants.is_empty() {
            return Ok(None);
        }
        let ty = self.resolved(t.ty());
        let arg_ty = args[idx].1.ty;
        let mut variants = variants.into_iter();
        let next = |s: &mut Self, w: &mut W| {
            let variant = variants.next()?;
            Some(
                s.is_variant(enum_val.clone(), variant, enum_ty, w)
                    .and_then(|is| {
                        s.case_of(
                            is,
                            |s, w| {
                                let mut variant_args = args.clone();
                                variant_args[idx].1 = super::forms::known_of(
                                    Value::Node(fair_names::symbols::Holder::Decl(
                                        variant.symbol(),
                                    )),
                                    arg_ty,
                                );
                                s.called(t, target, of, &variant_args, w)
                                    .map(|(value, _)| value)
                            },
                            w,
                        )
                    }),
            )
        };
        self.first_holding(ty, true, next, w).map(Some)
    }

    /// The value of a call of `of` at `args` that the interpreter does not fold, with
    /// the term a law's trigger matches it by: its body with the arguments
    /// bound where it holds no hole, and otherwise an application with its
    /// contract. The application is made only where the session gives laws.
    ///
    /// # Errors
    /// A body that holds an error is that error for every domain: the call
    /// has no value and rests on it, as the contract does not stand in.
    fn called_by_domain(
        &mut self,
        t: TermRef<'m>,
        of: Callable,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        let model = self.model;
        let at = t.at();
        let ty = self.resolved(t.ty());
        let values = self.call_values(args, w)?;
        let callee = ReadBy::from(of);
        if let Callable::Fn(fn_id) = of
            && model.reads_held(fn_id)
            && args.len() == 1
            && let Some(applied) = self.call_reads_held(t, fn_id, args, &values, w)?
        {
            return Ok((applied.clone(), applied));
        }
        let callable = match model.bodies().open(of) {
            Ok(callable) => callable,
            Err(why) => return Err(Why::Error(why.clone())),
        };
        // `stands_in` gives what stands in place of a body or a contract.
        let in_place = self.in_place_at(of, t);
        let is_stated = self.is_stated_of(Generic::from(of), t);
        let Some(callable) = callable else {
            let applied = self.contract_applied(t, callee, args, &values, w)?;
            return Ok((applied.clone(), applied));
        };
        let bound = bound_to(&callable.params(), args, w);
        let root = callable.root();
        let at_types = self.at_types(of, Some(t));
        // No application is of such a function at a type that a law holds at every sort of.
        if self.within.laws().reads_its_types(of) && at_types.types.is_none() {
            let value = self.known_body((of, Some(t)), (root, at), bound, w)?;
            let value = value.retyped(ty);
            return Ok((value.clone(), value));
        }
        if let Some(limits) = undecided_limits(root) {
            if in_place.is_some_and(|rules| !rules.is_empty()) {
                let applied = self.contract_applied(t, callee, args, &values, w)?;
                return Ok((applied.clone(), applied));
            }
            let applied = self.call_contract((t, of, args), &values, root, bound, limits, w)?;
            return Ok((applied.clone(), applied));
        }
        let binding = CallBinding {
            args,
            values: &values,
            bound: &bound,
        };
        if let Some(rules) = &in_place {
            return self.called_by_rules((t, of, callee, ty), &binding, rules, w);
        }
        if self.reads_by_law(of, w) && is_stated.is_ok() {
            self.ask_law(Defined::Call(at_types, None));
            if model.promised(callee).next().is_some() && self.may_rest_on(callee) {
                self.ask_law(Defined::Promised(at_types));
            }
            let applied = self.application(t, callee, args, &values, w)?;
            let applied = Meant::answer(applied, ty, w)?;
            return Ok((applied.clone(), applied));
        }
        // A call of a function or a definition that reaches itself is its
        // application, which the law of its body says is its body.
        if self.std_only().is_some() && self.stays_a_call(of) {
            // A domain that knows a call by its law alone would read that law here.
            if w.reads_by_law() {
                is_stated?;
            }
            return self.call_recursive((t, of, args, ty), &values, root, bound, w);
        }
        // A call at arguments a call of the same function in the same frame
        // was read at is that call's value, so two reads of it are one.
        let moments = self.moments();
        let read_at = args_as_read(&values, args);
        let found = self.inlined(t, (at_types, &read_at, moments), w);
        let made = if self.std_only().is_some() {
            let made = self.application(t, callee, args, &values, w)?;
            Some(Meant::answer(made, ty, w)?)
        } else {
            None
        };
        if let Some(value) = found {
            let made = made.unwrap_or_else(|| value.clone());
            return Ok((value, made));
        }
        if let Some(made) = &made {
            let (func, _) = self.call_func(t, callee, args, w)?;
            let sort = self.sort_of(ty, w)?;
            if w.keeps_call(&func, &sort) {
                self.ask_law(Defined::Call(at_types, self.placed_at(of)));
                return Ok((made.clone(), made.clone()));
            }
        }
        let value = self.inline(t, (at_types, read_at, moments), w, |s, w| {
            s.call_body_or_contract((t, of, callee, ty), &binding, root, w)
        })?;
        let made = made.unwrap_or_else(|| value.clone());
        Ok((value, made))
    }

    /// What `read` gives, which reads the body of the call `t` of `of` at `args`, kept for
    /// the next read of such a call. A body that read a call of the step names that call
    /// anew each time it is read, so it is not kept.
    fn inline(
        &mut self,
        t: TermRef<'m>,
        (of, args, moments): (AtTypes<Callable>, Vec<ReadAt<'m, W>>, Moments),
        w: &mut W,
        read: impl FnOnce(&mut Self, &mut W) -> Meaning<'m, W>,
    ) -> Meaning<'m, W> {
        let call_reads = self.call_reads;
        self.inlining.push(Inlining {
            scopes: self.inner.len(),
            entered: self.reaches,
            under: None,
            stated: Vec::new(),
        });
        let gives = read(self, w);
        let (stated, under) =
            (self.inlining.pop()).map_or_else(Default::default, |body| (body.stated, body.under));
        let rests = self.rests_of(t);
        for one in &stated {
            self.note_stated(one, &rests.reach);
        }
        let gives = gives?;
        if self.call_reads == call_reads {
            self.innermost_mut().inlined.push(Inlined {
                of,
                args,
                moments,
                gives: gives.clone(),
                stated: stated.into(),
                under,
            });
        }
        Ok(gives)
    }

    /// What the call `t` of `of` at `args` gave where the goal read it by its body before,
    /// with what is stated of the calls that body makes given here. A body that states
    /// something of a member it binds is read again instead.
    fn inlined(
        &mut self,
        t: TermRef<'m>,
        (of, args, moments): (AtTypes<Callable>, &[ReadAt<'m, W>], Moments),
        w: &mut W,
    ) -> Option<Meant<'m, W>> {
        let layers = self.layers().rev();
        let alike: Vec<&Inlined<'m, W>> = (layers.flat_map(|layer| layer.inlined.iter()))
            .filter(|one| one.of == of && one.args == args && one.moments == moments)
            .collect();
        let rests = self.rests_of(t);
        let lasts = |under| self.reach.iter().any(|(nth, _)| *nth == under);
        let known = alike.iter().find(|one| one.under.is_none_or(lasts));
        let again = || {
            let mut alike = alike.iter().filter(|_| !rests.is_unshown);
            alike.find(|one| one.stated.iter().all(|one| !one.of_member))
        };
        let one = known.or_else(again)?;
        let (gives, stated) = (one.gives.clone(), Rc::clone(&one.stated));
        let is_given = known.is_some();
        for one in &*stated {
            self.note_stated(one, &rests.reach);
        }
        if !is_given {
            for one in &*stated {
                self.give_stated(one, &rests.reach, w);
            }
            self.innermost_mut().inlined.push(Inlined {
                of,
                args: args.to_vec(),
                moments,
                gives: gives.clone(),
                stated,
                under: rests.reach.last().copied(),
            });
        }
        Some(gives)
    }

    /// Each input that the line of `of` states, by its type and the one of `args` passed
    /// for it, with what the type parameters they name are of: none where the line does
    /// not take that many.
    fn inputs_of<'a>(
        &self,
        of: ReadBy,
        args: &'a Passed<'m, W>,
    ) -> Option<(Generic, Inputs<'a, 'm, W>)> {
        let signed = self.model.signed();
        let (generic, takes, args) = if let ReadBy::Op(op) = of {
            let interface = signed.names().symbols().owner(op);
            let called = Callee::Provided(Provided::Contract(op)).sig(signed.sigs());
            // The value the op is called on is one of the interface.
            let inputs = args.get(1..)?;
            let takes = called.ok()?.takes(signed.sigs());
            (Generic::Interface(interface), takes, inputs)
        } else {
            let callable = of.callable()?;
            let takes = self.promised_call(callable)?.takes;
            (Generic::from(callable), takes, args.as_slice())
        };
        let each = takes.len() == args.len();
        let inputs = takes.into_iter().zip(args.iter().map(|(_, arg)| arg));
        each.then(|| (generic, inputs.collect()))
    }

    /// Whether the interpreter tells that the line of `of`, called at `t`, takes `args`:
    /// the type of each input says nothing of its values, or takes the known value that
    /// is passed.
    fn is_told_to_take(
        &mut self,
        (of, t): (ReadBy, TermRef<'m>),
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> bool {
        let signed = self.model.signed();
        let Some((generic, inputs)) = self.inputs_of(of, args) else {
            return false;
        };
        self.call_frame((generic, t), None, Vec::new(), |s| {
            inputs.into_iter().all(|(ty, arg)| {
                let ty = s.resolved(ty);
                let said = signed.said_of(ty);
                if said.among.is_empty() && said.refines.is_empty() {
                    return true;
                }
                if arg.whole().is_none() || !s.may_ask(ty) {
                    return false;
                }
                let takes = s.of_type(arg, ty, t.at(), w);
                let takes = takes.and_then(|takes| takes.known_truth());
                takes.is_ok_and(|takes| takes == Some(true))
            })
        })
    }

    /// That the line of `of`, called at `t`, takes `args`: none where what the type of an
    /// input asks cannot be stated here.
    fn is_taken(
        &mut self,
        (of, t): (ReadBy, TermRef<'m>),
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Option<W::Truth> {
        let (generic, inputs) = self.inputs_of(of, args)?;
        self.call_frame((generic, t), None, Vec::new(), |s| {
            let mut all = Vec::with_capacity(inputs.len());
            for (ty, arg) in inputs {
                let ty = s.resolved(ty);
                if !s.may_ask(ty) {
                    return None;
                }
                let typed = match s.says_by_name(ty) {
                    Some(says) => s.says_of(arg, ty, &says, t.at(), w),
                    None => (s.says_all(arg, ty, t.at(), w)).and_then(|typed| typed.into_truth(w)),
                };
                all.push(typed.ok()?);
            }
            Some(truths::all(all, w))
        })
    }

    /// Whether what `ty` asks of a value may be stated here: it reads, and is not what is
    /// read now.
    fn may_ask(&self, ty: TyId) -> bool {
        let types = self.model.signed().types();
        types.ty(ty).rests_on().is_none() && !self.is_read_now(ty)
    }

    /// Whether a condition that `ty` asks of a value is one being read.
    pub(super) fn is_read_now(&self, ty: TyId) -> bool {
        !self.refining.is_empty() && {
            let asks = self.model.signed().asks(ty);
            asks.iter().any(|ask| self.refining.contains(&ask.refine))
        }
    }

    /// `holds`, which is so of the call `t` of `of` at values its line takes, where the goal
    /// itself shows of `args` what it may not take as shown, with the number of each truth
    /// that shows the rest: none where that cannot be stated here.
    fn where_taken(
        &mut self,
        (of, t, args): (ReadBy, TermRef<'m>, &Passed<'m, W>),
        holds: Truthful<'m, W>,
        w: &mut W,
    ) -> Option<(Truthful<'m, W>, Vec<usize>)> {
        let rests = self.rests_of(t);
        if rests.on_nothing() || self.is_told_to_take((of, t), args, w) {
            return Some((holds, Vec::new()));
        }
        if !rests.is_unshown {
            return Some((holds, rests.reach));
        }
        let taken = self.is_taken((of, t), args, w)?;
        Some((holds.map(|holds| w.implies(taken, holds)), Vec::new()))
    }

    /// Gives `holds`, which the design states or shows of the call `t` of `of` at `args`, of
    /// values its line takes, as [`Self::where_taken`] says.
    fn assume_of_call(
        &mut self,
        call: (ReadBy, TermRef<'m>, &Passed<'m, W>),
        holds: Truthful<'m, W>,
        given: Given<'m>,
        w: &mut W,
    ) {
        match self.where_taken(call, holds, w) {
            Some((holds, rests)) if rests.is_empty() => self.assume(holds, given, w),
            Some((holds, rests)) => self.assume_where_reached(&rests, holds, given, w),
            None => {}
        }
    }

    /// Gives `holds`, which is so of the call read now where each of `rests`, the numbers
    /// of truths that reach it, holds.
    fn assume_where_reached(
        &mut self,
        rests: &[usize],
        holds: Truthful<'m, W>,
        given: Given<'m>,
        w: &mut W,
    ) {
        let holds = match holds {
            Ok(holds) => holds,
            Err(why) => return self.assume(Err(why), given, w),
        };
        let stated = StatedOf {
            holds,
            given,
            reach: Vec::new(),
            of_member: false,
        };
        self.note_stated(&stated, rests);
        self.give_stated(&stated, rests, w);
    }

    /// Gives what `stated` says of the call read now, or of one that its body makes, where
    /// each of `rests`, by which its arguments are of their types, holds.
    fn give_stated(&mut self, stated: &StatedOf<'m, W>, rests: &[usize], w: &mut W) {
        // The domain follows the cases around the part itself.
        let opened = self.reach.iter().filter_map(|(nth, reach)| match reach {
            Reach::Opening(holds) => rests.contains(nth).then_some(holds),
            Reach::Case(_) => None,
        });
        let reach: Vec<W::Truth> = opened.chain(&stated.reach).cloned().collect();
        let holds = if reach.is_empty() {
            stated.holds.clone()
        } else {
            let reach = truths::all(reach, w);
            w.implies(reach, stated.holds.clone())
        };
        self.assume(Ok(holds), stated.given.clone(), w);
    }

    /// Notes for the body read now what is `stated` of a call it makes here, or of one that
    /// this one's body makes, where each of `rests` holds.
    fn note_stated(&mut self, stated: &StatedOf<'m, W>, rests: &[usize]) {
        let scopes = self.inner.len();
        let Some(body) = self.inlining.last_mut() else {
            return;
        };
        let (around, inside): (Vec<_>, Vec<_>) = (self.reach.iter())
            .filter(|(nth, _)| rests.contains(nth))
            .partition(|(nth, _)| *nth < body.entered);
        body.under = body.under.max(around.last().map(|(nth, _)| *nth));
        let inside = inside.into_iter().map(|(_, reach)| reach.truth());
        body.stated.push(StatedOf {
            holds: stated.holds.clone(),
            given: stated.given.clone(),
            reach: inside.chain(&stated.reach).cloned().collect(),
            of_member: stated.of_member || scopes > body.scopes,
        });
    }

    /// The value of a call whose body `rules` stand in place of, with the term a law's
    /// trigger matches it by. No rule leaves the call closed: nothing is said of it.
    ///
    /// What a rule says in place of a body leaves what that computes of known values. A
    /// rule of a function that takes none stands in for its one value.
    fn called_by_rules(
        &mut self,
        (t, of, callee, ty): (TermRef<'m>, Callable, ReadBy, TyId),
        binding: &CallBinding<'_, 'm, W>,
        rules: &[RuleId],
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        let CallBinding {
            args,
            values,
            bound,
        } = *binding;
        let known = (!args.is_empty()).then(|| self.declarative_call(of, bound, t.at()));
        if let Some(known) = known.flatten() {
            let (value, made) = (known?, self.application(t, callee, args, values, w)?);
            let made = Meant::answer(made, ty, w)?;
            let same = self.equal(made.clone(), value.clone(), t.at(), w)?;
            self.assume(Ok(same), Given::new(GivenOf::Built, None, self.model), w);
            return Ok((value, made));
        }
        let value = self.applied(t, callee, args, values, w)?;
        if !rules.is_empty() {
            self.give_type_beside((of, t), args, &value, w);
        }
        Ok((value.clone(), value))
    }

    fn call_body_or_contract(
        &mut self,
        call: (TermRef<'m>, Callable, ReadBy, TyId),
        binding: &CallBinding<'_, 'm, W>,
        root: TermRef<'m>,
        w: &mut W,
    ) -> Result<Meant<'m, W>, Why> {
        let (t, of, callee, ty) = call;
        let CallBinding {
            args,
            values,
            bound,
        } = *binding;
        let (func, calling) = self.call_func(t, callee, args, w)?;
        let sort = self.sort_of(ty, w)?;
        let this = RefCell::new(&mut *self);
        let body_meant: RefCell<Option<(W::Value, Meant<'m, W>)>> = RefCell::new(None);
        let mut body = |w: &mut W| -> W::Value {
            let mut session = this.borrow_mut();
            let (val, structured) = session.call_body_structured((of, t), root, bound.clone(), w);
            if let Some(m) = structured {
                *body_meant.borrow_mut() = Some((val.clone(), m));
            }
            val
        };
        let mut contract = |w: &mut W, applied: &W::Value| -> W::Truth {
            let mut session = this.borrow_mut();
            match Meant::answer(applied.clone(), ty, w) {
                Ok(applied) => session.call_same((of, t), root, bound.clone(), applied, w),
                Err(why) => session.truth_or_failed(Err(why), w),
            }
        };
        let value = w.call(
            &func,
            calling,
            values.to_vec(),
            &sort,
            &mut body,
            &mut contract,
        );
        let value = match body_meant.into_inner() {
            Some((body_val, structured)) if body_val == value => structured.retyped(ty),
            _ => Meant::answer(value, ty, w)?,
        };
        // The body of an op, and one read inside a "for every", says of what type its value
        // is, but where rules stand in for what it calls, where it takes named rules to show
        // it, or where reading that does not end.
        let is_apart = matches!(of, Callable::Fn(_)) && !self.inside();
        let is_shown_by_rules = || !self.model.declaration(of.symbol()).holds_by().is_empty();
        if is_apart
            || self.is_by_named()
            || self.within.laws().is_unending(of)
            || is_shown_by_rules()
        {
            self.give_type_beside((of, t), args, &value, w);
        }
        Ok(value)
    }

    /// Gives the type of `value`, what the call `t` of `of` gives, beside the body or the rules
    /// that the domain reads of the call, where that helps it and the goal may rest on it.
    fn give_type_beside(
        &mut self,
        (of, t): (Callable, TermRef<'m>),
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        w: &mut W,
    ) {
        let callee = ReadBy::from(of);
        let may_help = w.takes_types() && self.within.laws().typed_by_body(of);
        if may_help && self.may_rest_on(callee) {
            self.give_type((callee, t), args, value, w);
        }
    }

    /// Gives the domain that `value`, what the call `t` of `of` gives, is of its type. The
    /// check of a body shows that of the inputs `of` takes, so it is given of those alone.
    fn give_type(
        &mut self,
        (of, t): (ReadBy, TermRef<'m>),
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        w: &mut W,
    ) {
        let (at, ty) = (t.at(), self.resolved(t.ty()));
        let each = self.says_at_once(ty);
        if each.is_empty() {
            return;
        }
        let Some(taken) = self.takes_at_body((of, t), args, w) else {
            return;
        };
        // Each provider's definition shows the type of what an op gives.
        let is_shown = |s: &Self| match of {
            ReadBy::Op(op) => s.is_stated_of(interface_of(s.model, op), t),
            ReadBy::Fn(_) | ReadBy::Method(_) | ReadBy::Answer(_) => Ok(()),
        };
        if w.reads_by_law() {
            let holds = self.where_so(&taken, w, |s, w| {
                is_shown(s)?;
                s.of_type(value, ty, at, w)?.into_truth(w)
            });
            let holds = holds.map(|holds| w.implies(taken, holds));
            let given = Given::new(GivenOf::Contract(of, at), None, self.model);
            self.assume(holds, given, w);
            return;
        }
        for says in each {
            let holds = self.where_so(&taken, w, |s, w| {
                is_shown(s)?;
                s.given_of(value, ty, &says, at, w)
            });
            let holds = holds.map(|holds| w.implies(taken.clone(), holds));
            let given = Given::new(says.given_by(of, at), None, self.model);
            self.assume(holds, given, w);
        }
    }

    /// What `read` gives of a value that is of its type where `taken` holds, which what its
    /// type asks of it rests on.
    fn where_so<T>(
        &mut self,
        taken: &W::Truth,
        w: &mut W,
        read: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> T {
        if is_known(taken, true, w) {
            return read(self, w);
        }
        let reach = Reach::Opening(taken.clone());
        self.reached_by(reach, w, |s, w| s.asking(|s| read(s, w)))
    }

    /// That the body of `of` takes `args` at the call `t`, and all that it asks of them: none
    /// where that cannot be stated here. True where there is no body: what gives the value
    /// then gives one of its type for any.
    fn takes_at_body(
        &mut self,
        (of, t): (ReadBy, TermRef<'m>),
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Option<W::Truth> {
        let by_body = of.callable().filter(|of| {
            let body = self.model.bodies().sound(*of);
            body.is_some_and(|body| undecided_limits(body.root()).is_none())
        });
        let Some(body) = by_body else {
            return Some(w.truth_of(true));
        };
        if !self.model.shows_type_where_shared(body) {
            self.is_stated_of(Generic::from(body), t).ok()?;
        }
        self.is_taken((of, t), args, w)
    }

    /// A recursive call in the domain: unfolds one structural step when called on a
    /// structurally matched constructed value or at a top-level refinement, else
    /// records the body-unfolding law and emits the symbolic application.
    fn call_recursive(
        &mut self,
        (t, of, args, ty): (TermRef<'m>, Callable, &Passed<'m, W>, TyId),
        values: &[W::Value],
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        let callee = ReadBy::from(of);
        let (at_types, moments) = (self.at_types(of, Some(t)), self.moments());
        let read_at = args_as_read(values, args);
        if let Some(cached) = self.inlined(t, (at_types, &read_at, moments), w) {
            let applied = self.application(t, callee, args, values, w)?;
            let applied_meant = Meant::answer(applied, ty, w)?;
            return Ok((cached, applied_meant));
        }
        let has_constructed = has_reducible_recursive_arg(root, &bound, args);
        let top_refinement = !self.refining.is_empty() && self.inner.is_empty();
        let depth = self
            .unfolding_recursive
            .iter()
            .filter(|&&f| f == of)
            .count();
        let can_unfold = (has_constructed && depth < 8) || (top_refinement && depth == 0);
        if can_unfold {
            let unfolded = self.inline(t, (at_types, read_at, moments), w, |s, w| {
                s.unfolding_recursive.push(of);
                let read = s.call_frame((Generic::from(of), t), None, bound, |s| s.meant(root, w));
                s.unfolding_recursive.pop();
                read
            })?;
            let applied = self.application(t, callee, args, values, w)?;
            let applied_meant = Meant::answer(applied, ty, w)?;
            let same = self.equal(applied_meant.clone(), unfolded.clone(), t.at(), w)?;
            let given = Given::new(GivenOf::Built, None, self.model);
            self.assume(Ok(same), given, w);
            return Ok((unfolded, applied_meant));
        }
        if self.unfolding_recursive.is_empty() && self.refining.is_empty() {
            self.ask_law(Defined::Call(at_types, self.placed_at(of)));
        }
        let applied = self.contract_applied(t, callee, args, values, w)?;
        Ok((applied.clone(), applied))
    }

    /// The value of the root `root` of the body of `of`, called at `t`, in
    /// a frame that binds `bound`, also returning its structured [`Meant`] when
    /// it carries a `Made`, `Listed`, or `Known` representation.
    fn call_body_structured(
        &mut self,
        (of, t): (Callable, TermRef<'m>),
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        w: &mut W,
    ) -> (W::Value, Option<Meant<'m, W>>) {
        self.call_frame((Generic::from(of), t), None, bound, |s| {
            let meant = s.meant(root, w);
            let structured = meant.as_ref().ok().and_then(|m| {
                matches!(
                    m.held,
                    super::session::Repr::Made(..)
                        | super::session::Repr::Listed(..)
                        | super::session::Repr::Placed(..)
                        | super::session::Repr::Known(_)
                )
                .then(|| m.clone())
            });
            let val = s.value_or_failed(meant, root.ty(), w);
            (val, structured)
        })
    }

    /// That `applied`, the application of `of` called at `t`, is the value
    /// of the root `root` of its body.
    fn call_same(
        &mut self,
        (of, t): (Callable, TermRef<'m>),
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        applied: Meant<'m, W>,
        w: &mut W,
    ) -> W::Truth {
        let same = self.call_frame((Generic::from(of), t), None, bound, |s| {
            let value = s.meant(root, w)?;
            s.equal(applied, value, root.at(), w)
        });
        self.truth_or_failed(same, w)
    }

    /// Evaluates a single-argument `reads_held` function on a held thing as the
    /// atom `Part::Read(fn_id)` under its held root, branching over declared held
    /// values for a symbolic held argument, or returning `None` for a bare `path`.
    fn call_reads_held(
        &mut self,
        t: TermRef<'m>,
        fn_id: FnId,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let now = self.moments().0;
        let (_, arg) = &args[0];
        let known_root = arg.origin.store_at().or_else(|| {
            let id = arg
                .declared
                .and_then(ValueId::of)
                .filter(|&id| self.model.is_held_value(id))?;
            Some((self.model.root(id), now))
        });
        if let Some((root, moment)) = known_root {
            return self
                .call_reads_held_at(t, fn_id, (root, moment), args, w)
                .map(Some);
        }
        let own_ty = self.resolved(arg.placed().map_or(arg.ty, |inner| inner.ty));
        let things = self.held_things_at(own_ty);
        if things.is_empty() {
            return Ok(None);
        }
        let (ty, at, truth_ty) = (self.resolved(t.ty()), t.at(), self.truth_ty()?);
        let mut cases = Vec::with_capacity(things.len() + 1);
        for (id, decl_ty) in things {
            let decl = self.declared_value(id, decl_ty, at, w)?;
            let decl = self.read_into(decl, arg.ty, at, w)?;
            let eq = Meant::answer_truth(self.equal(arg.clone(), decl, at, w)?, truth_ty, w)?;
            let root = self.model.root(id);
            cases.push(self.case_of(
                eq,
                |s, w| s.call_reads_held_at(t, fn_id, (root, now), args, w),
                w,
            )?);
        }
        let otherwise = super::forms::known_of(Value::Truth(true), truth_ty);
        cases.push(self.case_of(
            otherwise,
            |s, w| s.call_reads_held_fallback(t, fn_id, args, values, w),
            w,
        )?);
        let mut iter = cases.into_iter();
        self.first_holding(ty, true, |_, _| iter.next().map(Ok), w)
            .map(Some)
    }

    /// Each declared thing that a value of `ty` may be, with its type: those of the very type
    /// of an arm, since a file that holds another type is no value of it.
    fn held_things_at(&self, ty: TyId) -> Vec<(ValueId, TyId)> {
        let signed = self.model.signed();
        let arms: Vec<TyId> = (signed.types().ty(ty).arms_of().into_iter())
            .map(Ty::id)
            .collect();
        (self.model.held_things_of(ty))
            .filter_map(|id| Some((id, signed.sigs().value(id)?)))
            .filter(|(_, of)| arms.contains(of))
            .collect()
    }

    fn call_reads_held_fallback(
        &mut self,
        t: TermRef<'m>,
        fn_id: FnId,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let of = Callable::Fn(fn_id);
        let callable = self
            .model
            .bodies()
            .open(of)
            .map_err(|why| Why::Error(why.clone()))?;
        if let Some(callable) = callable
            && let Some(limits) = undecided_limits(callable.root())
        {
            let bound = bound_to(&callable.params(), args, w);
            return self.call_contract((t, of, args), values, callable.root(), bound, limits, w);
        }
        self.contract_applied(t, ReadBy::Fn(fn_id), args, values, w)
    }

    /// Evaluates a single-argument `reads_held` function at known `(root, moment)`
    /// as `Atom::Held(root, moment).with(Part::Read(fn_id))`.
    fn call_reads_held_at(
        &mut self,
        t: TermRef<'m>,
        fn_id: FnId,
        (root, moment): (Root, crate::moment::Moment),
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let atom = Atom::of(AtomOf::Held(root, moment)).with(Part::Read(fn_id));
        let was_cached = self.has_atom(&atom);
        let applied = self.atom(&atom, t.ty(), t.at(), w)?;
        if !was_cached
            && let of = Callable::Fn(fn_id)
            && !self.gives_contract(ReadBy::Fn(fn_id))
            && !self.reads_by_law(of, w)
            && let Some(callable) = self
                .model
                .bodies()
                .open(of)
                .map_err(|why| Why::Error(why.clone()))?
            && let Some(limits) = undecided_limits(callable.root())
        {
            let mut bound_args = args.clone();
            bound_args[0].1 = bound_args[0].1.clone().at_store(root, moment);
            let bound = bound_to(&callable.params(), &bound_args, w);
            self.assume_contract_limits(
                (t, of, &bound_args),
                &applied,
                callable.root(),
                bound,
                limits,
                w,
            );
        }
        Ok(applied)
    }

    /// Assumes the undecided contract bounds `limits` on `applied`.
    fn assume_contract_limits(
        &mut self,
        (t, of, args): (TermRef<'m>, Callable, &Passed<'m, W>),
        applied: &Meant<'m, W>,
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        limits: UndecidedBounds<'m>,
        w: &mut W,
    ) {
        let callee = ReadBy::from(of);
        let generic = Generic::from(of);
        let said = self.is_stated_of(generic, t).and_then(|()| {
            self.call_frame((generic, t), Some(callee), bound, |s| {
                let said = s.bounded(root.at(), (applied.clone(), t.ty()), limits, w);
                let said: Result<Vec<W::Truth>, Why> = said.into_iter().collect();
                said.map(|said| truths::all(said, w))
            })
        });
        let given = Given::new(GivenOf::Contract(callee, t.at()), None, self.model);
        self.assume_of_call((callee, t, args), said, given, w);
    }

    /// A call of a function or a definition whose body states only what
    /// its value is among and what holds of it: an application, with that
    /// assumed.
    fn call_contract(
        &mut self,
        (t, of, args): (TermRef<'m>, Callable, &Passed<'m, W>),
        values: &[W::Value],
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        limits: UndecidedBounds<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let callee = ReadBy::from(of);
        let applied = self.contract_applied(t, callee, args, values, w)?;
        if self.gives_contract(callee) || self.reads_by_law(of, w) {
            return Ok(applied);
        }
        self.assume_contract_limits((t, of, args), &applied, root, bound, limits, w);
        Ok(applied)
    }

    /// The application of `of` at the call `t`, noted for a readback.
    fn applied(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let calling_of = self.calling_of(of, Some(t), t.ty());
        let value = self.application(t, of, args, values, w)?;
        let applied = Meant::answer(value.clone(), self.resolved(t.ty()), w)?;
        let gives_at = self.gives_at(of.callee(), &self.types_read_at(of, t));
        self.innermost_mut().applied.push(Applied {
            gives_at: gives_at.map(|_| of),
            calling_of,
            at: t.at(),
            args: args.iter().map(|(_, arg)| arg.clone()).collect(),
            value,
        });
        Ok(applied)
    }

    /// A call of `of` that the domain knows only by its contract, or the
    /// checker computes: an application of a function of its own, with
    /// what the call's type asks assumed of the result.
    fn contract_applied(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(given) = self.given_at_case(t, of, args) {
            return given;
        }
        if let Some(when) = self.given_in_run(t, of, args, w) {
            return when;
        }
        // What an op on a value promises is given of each call alone.
        let by_law = of.callable().filter(|of| self.reads_by_law(*of, w));
        let may_rest = self.may_rest_on(of);
        if let Some(of) = by_law
            && may_rest
            && self.is_stated_of(Generic::from(of), t).is_ok()
        {
            self.ask_law(Defined::Promised(self.at_types(of, Some(t))));
        }
        let applied = self.applied(t, of, args, values, w)?;
        if let Some(held) = self.pinned(t, of, args, &applied, w) {
            let given = Given::new(GivenOf::Pinned, None, self.model);
            self.assume(held, given, w);
        }
        // What a call gives is a value of its type, each part of it too, but
        // for a refinement being read, whose reading would make the call again.
        if let ReadBy::Op(op) = of
            && !may_rest
            && (self.model.promised(of).next().is_some() || !self.says(t.ty()).is_empty())
        {
            self.held_back.insert(op);
        }
        if by_law.is_some() || !may_rest {
            return Ok(applied);
        }
        self.give_type((of, t), args, &applied, w);
        Ok(applied)
    }

    /// That `applied`, what the call `t` of `of` gives for `args`, is what
    /// the question holds it to: the first that says something of `args`,
    /// where several do. None where it holds `of` to nothing at the types of the call.
    fn pinned(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        applied: &Meant<'m, W>,
        w: &mut W,
    ) -> Option<Truthful<'m, W>> {
        if !self.is_held(of) {
            return None;
        }
        let types = self.types_read_at(of, t);
        let gives_at = self.gives_at(of.callee(), &types).map(|_| of);
        let pins = self.pins.iter().filter(|(by, _)| by.covers(&gives_at));
        let pins: Vec<Pin> = pins.map(|(_, pin)| pin.clone()).collect();
        if pins.is_empty() {
            return None;
        }
        let mut each = |s: &mut Self| {
            let mut free = w.truth_of(true);
            let mut all = Vec::with_capacity(pins.len());
            for pin in &pins {
                let Held { says, same } = match pin {
                    Pin::Value(value) => {
                        let ty = s.resolved(t.ty());
                        let pin = Meant::answer(s.write(value, ty, w)?, ty, w)?;
                        Held {
                            says: w.truth_of(true),
                            same: s.equal(applied.clone(), pin, t.at(), w)?,
                        }
                    }
                    Pin::Law(rule, nth) => {
                        let Some(said) = s.defined_as((*rule, *nth), args, applied, w)? else {
                            continue;
                        };
                        said
                    }
                    Pin::Allowed(answer) => {
                        let Some(call) = of.callable().and_then(|of| s.promised_call(of)) else {
                            continue;
                        };
                        let given: Vec<_> = args.iter().map(|(_, arg)| arg.clone()).collect();
                        let ty = s.truth_ty()?;
                        let one = Meant::known(Interim::from(EvalValue::Truth(*answer)), ty);
                        let mut head = s.head().under(Opens::Callee);
                        head.types.clone_from(&types);
                        let meets = s.framed(head, Vec::new(), |s| {
                            s.meets_all(&call, &given, &one, t.at(), w)
                        })?;
                        let holds = if *answer { meets } else { w.not(meets) };
                        let value = Meant::answer_truth(holds, ty, w)?;
                        Held {
                            says: w.truth_of(true),
                            same: s.equal(applied.clone(), value, t.at(), w)?,
                        }
                    }
                    Pin::Stated => {
                        let given: Vec<_> = args.iter().map(|(_, arg)| arg.clone()).collect();
                        let Some(value) = s.answer_at((of, types.clone()), &given, w)? else {
                            continue;
                        };
                        Held {
                            says: w.truth_of(true),
                            same: s.equal(applied.clone(), value, t.at(), w)?,
                        }
                    }
                    Pin::Tried(nth) => {
                        let given: Vec<_> = args.iter().map(|(_, arg)| arg.clone()).collect();
                        let Some(value) = s.tried_at((of, *nth), &given, t.ty(), w)? else {
                            continue;
                        };
                        // One that is no value of the type fails what the type states of the call.
                        Held {
                            says: w.truth_of(true),
                            same: s.equal(applied.clone(), value, t.at(), w)?,
                        }
                    }
                };
                let here = w.and(free.clone(), says.clone());
                all.push(w.implies(here, same));
                let passed = w.not(says);
                free = w.and(free, passed);
            }
            Ok(truths::all(all, w))
        };
        Some(each(self))
    }

    /// What the equation `nth` of those of `rule` that define something holds
    /// `applied`, what `args` give, to. None where it is of values of other
    /// types.
    fn defined_as(
        &mut self,
        (rule, nth): (RuleId, usize),
        args: &Passed<'m, W>,
        applied: &Meant<'m, W>,
        w: &mut W,
    ) -> Result<Option<Held<W::Truth>>, Why> {
        let contract = self.model.handle::<kind::Rule>(rule).given_law();
        let plan = contract.map(super::forms::law_plan);
        let unread = || Why::Fault(fair_value::CheckerFault::MalformedTerm);
        let plan = plan.ok_or_else(unread)?;
        let defines = plan.defines(self.model).into_iter().nth(nth);
        let defines = defines.ok_or_else(unread)?;
        if defines.takes.len() != args.len() {
            return Err(unread());
        }
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(args.len());
        let (mut vars, mut tys) = (Vec::with_capacity(args.len()), Vec::new());
        for (at, (_, arg)) in defines.takes.iter().zip(args) {
            let (local, ty, _) = plan.vars.get(*at).ok_or_else(unread)?;
            if self.resolved(*ty) != self.resolved(arg.ty) {
                return Ok(None);
            }
            vars.push(self.value(arg.clone(), w)?);
            tys.push(*ty);
            bound.push((*local, LocalBound::Value(arg.clone())));
        }
        let at = defines.gives.at();
        let head = self.head().under(Opens::Law);
        self.within((head, bound), Keeps::Reads, at, w, |s, w| {
            let (says, same) = s.where_stated((&vars, &tys), &plan.guards, at, w, |s, w| {
                let gives = s.meant(defines.gives, w)?;
                s.equal(applied.clone(), gives, at, w)
            })?;
            Ok(Some(Held { says, same }))
        })
    }

    /// States in the goal's own scope each call of `unstated` at its
    /// argument values, as a call written there is read, so each model of a
    /// question asked again gives it a value. Whether it stated one it had
    /// not.
    pub fn state(&mut self, unstated: &[Unstated<'m>], w: &mut W) -> bool {
        let mut stated = false;
        for one in unstated {
            // A call with no meaning at these values is left unstated.
            stated |= self.stated_at(one, w).unwrap_or(false);
        }
        stated
    }

    /// States the call `one` at its argument values, where the goal read
    /// its term and no application of it is stated at those values.
    fn stated_at(&mut self, one: &Unstated<'m>, w: &mut W) -> Result<bool, Why> {
        let at = one.at.node();
        let (Some(of), Some(called)) = (one.at.read_by(), self.memo.called.get(&at).cloned())
        else {
            return Ok(false);
        };
        let args: Vec<Value> = one.args.iter().cloned().map(Value::from).collect();
        let stated = (self.outer.applied.iter()).any(|call| {
            call.gives_at.of == of
                && call.at == at
                && call.args.iter().map(Meant::whole).eq(args.iter().map(Some))
        });
        if stated || called.args.len() != args.len() {
            return Ok(false);
        }
        let lowered: Passed<'m, W> = (called.args.iter().zip(args))
            .map(|(arg, value)| {
                (
                    *arg,
                    Meant::known(Interim::from(value), self.resolved(arg.ty())),
                )
            })
            .collect();
        // The frames that the readback read it in are gone, and what they say of its types.
        let mut head = self.head().clone();
        head.rests.is_unshown |= one.at.is_unshown();
        self.reheaded(head, |s| {
            s.call_at(called.t, (called.target, called.of), &lowered, w)
        })?;
        Ok(true)
    }

    /// Whether the domain knows a call of `of` by a law of every call of it:
    /// it reads calls so, the goal rests on laws, and `of` reads no place.
    fn reads_by_law(&self, of: Callable, w: &W) -> bool {
        w.reads_by_law() && self.std_only().is_some() && !self.within.laws().reads_state(of)
    }

    /// Whether a call of `of` is its application, which the law of its body says is
    /// its body. Where named rules are all that is given of other calls, one that
    /// its body does not come back to is read in place, unless they speak of it.
    fn stays_a_call(&self, of: Callable) -> bool {
        let laws = self.within.laws();
        let is_read_in_place =
            self.is_by_named() && laws.called_again(of) && self.in_place_of(of).is_none();
        laws.recursive(of) && !is_read_in_place
    }

    /// The moments the frame on top reads, where the value of `of` rests on a
    /// place.
    fn placed_at(&self, of: impl Into<ReadBy>) -> Option<Moments> {
        (self.within.laws().reads_state(of)).then(|| self.moments())
    }

    /// The calling key of `of`, which gives a `gives`, at the current frame, called at `t` or
    /// else as the frame is of it: computed where the checker computes it, or evaluates the
    /// body of one that reaches itself, moment-indexed where it reads state, else its contract
    /// key.
    pub(super) fn calling_of(&self, of: ReadBy, t: Option<TermRef<'_>>, gives: TyId) -> CallingOf {
        let model = self.model;
        let laws = self.std_only().is_some();
        let read = self.read_at_types(of, t);
        let named = match self.placed_at(of) {
            Some((now, next)) => CallingOf::ReadsAt(read, now, next),
            None => CallingOf::By(read),
        };
        let types = model.signed().types();
        let is_at = |op: Op| op.computes_at(types, self.resolved(gives));
        let is_native =
            |one: FnId| model.vocab().computes(one) && model.vocab().fn_op(one).is_none_or(is_at);
        let computes = of.callable().filter(|one| {
            of.fn_id().is_some_and(is_native)
                || (laws
                    && self.stays_a_call(*one)
                    && !self.within.laws().reads_state(*one)
                    && model.bodies().sound(*one).is_some())
        });
        computes.map_or(named, |of| CallingOf::Computed(read.map(|_| of)))
    }

    /// What reads a call of `of`, at the types of [`Self::at_types`].
    fn read_at_types(&self, of: ReadBy, t: Option<TermRef<'_>>) -> AtTypes<ReadBy> {
        let types = of.callable().and_then(|of| self.at_types(of, t).types);
        AtTypes { of, types }
    }

    /// The function the call `t` of `of` at `args` is of: the one the
    /// checker computes, the one of a function that reads a place at the
    /// moments the frame reads, or the one its contract names.
    fn call_func(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<(W::Func, CallAt<'m>), Why> {
        let model = self.model;
        let named = self.calling_of(of, Some(t), t.ty());
        let mut takes: Vec<TyId> = (args.iter())
            .map(|(arg, _)| self.resolved(arg.ty()))
            .collect();
        if let Some(Callable::Answer(answer)) = of.callable()
            && let Some(at) = self.provider_of(answer)
            && let Some(first) = takes.first_mut()
        {
            *first = at;
        }
        let func = self.func(named, &takes, self.resolved(t.ty()), w)?;
        let calling = CallAt::new(Calling::new(named, model), t.at());
        Ok((func, calling.read_where(!self.is_read_as_shown())))
    }

    /// The application of the function of `of` at `values`, with no
    /// contract: what a call is as a value of the domain.
    fn application(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let (func, calling) = self.call_func(t, of, args, w)?;
        Ok(w.apply(&func, calling, values))
    }

    /// The meaning of a call of `target` at `args` that are all known: what
    /// the check computes, else its body that leaves nothing undecided. None
    /// where an argument is not known or the call is neither.
    fn called_known(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Fold<Meant<'m, W>> {
        let model = self.model;
        if matches!(target, CallTarget::Computed(Op::Sees))
            && let [(_, by), (_, node)] = args.as_slice()
            && let Some(by) = by.declared
            && let Some(node_val) = node.whole()
        {
            let ty = self.resolved(t.ty());
            let symbols = model.signed().names().symbols();
            let by = EvalValue::Node(fair_names::symbols::Holder::Decl(by));
            let node = match node_val.clone().leave() {
                Ok(node) => node,
                Err(why) => return Fold::Refused(Why::from(why)),
            };
            return match by.sees(&node, symbols, t.at()) {
                Ok(val) => Fold::Known(Meant::known(Interim::from(val), ty)),
                Err(why) => Fold::Refused(Why::from(why)),
            };
        }
        let native_known: Option<Vec<Value>> = if let CallTarget::Callable(Callable::Fn(of)) =
            target
            && matches!(model.vocab().given_fn(of), Some(GivenFn::Native { .. }))
        {
            args.iter()
                .map(|(_, arg)| {
                    arg.whole()
                        .filter(|v| (*v).clone().leave().is_ok())
                        .cloned()
                        .or_else(|| {
                            arg.declared
                                .map(|sym| Value::Node(fair_names::symbols::Holder::Decl(sym)))
                        })
                        .or_else(|| arg.whole().cloned())
                })
                .collect()
        } else {
            None
        };
        let known: Vec<Value> = if let Some(known) = native_known {
            known
        } else {
            let Some(known) = fold::all_known(args.iter().map(|(_, arg)| arg)) else {
                return Fold::Unfolded;
            };
            known.into_iter().cloned().collect()
        };
        let ty = self.resolved(t.ty());
        let meaning = match target {
            CallTarget::Computed(op) => self.computed_known(op, &known, ty, t.at()),
            CallTarget::Callable(of) if self.in_place_of(of).is_some() => return Fold::Unfolded,
            CallTarget::Callable(of) => {
                match self.known_callable_target(of, Some(&known), Some(ty), t.at(), w) {
                    Some(KnownTarget::Direct(meaning)) => meaning,
                    Some(KnownTarget::Body(params, root)) => {
                        let bound = bound_to(&params, args, w);
                        self.known_body((of, Some(t)), (root, t.at()), bound, w)
                    }
                    None => return Fold::Unfolded,
                }
            }
        };
        match meaning {
            Ok(meant) => Fold::Known(meant),
            Err(why) => Fold::Refused(why),
        }
    }

    /// The shared condition for a known call of `of` at `known` arguments of
    /// result type `ty`: a core op or native where it is one, else its sound
    /// body when its root is not undecided.
    fn known_callable_target(
        &mut self,
        of: Callable,
        known: Option<&[Value]>,
        ty: Option<TyId>,
        at: NodeRef,
        w: &mut W,
    ) -> Option<KnownTarget<'m, W>> {
        if let (Some(known), Some(ty)) = (known, ty) {
            if let Callable::Fn(fn_id) = of
                && let Some(op) = self.model.vocab().fn_op(fn_id)
                && op.computes_at(self.model.signed().types(), ty)
            {
                return Some(KnownTarget::Direct(self.computed_known(op, known, ty, at)));
            }
            if let Some(meaning) = self.known_call(of, known, ty, at, w) {
                return Some(KnownTarget::Direct(meaning));
            }
        }
        let callable = self.model.bodies().sound(of)?;
        let root = callable.root();
        if matches!(root.form(), Form::Undecided(_)) {
            return None;
        }
        Some(KnownTarget::Body(callable.params(), root))
    }

    /// The meaning of the root `root` of the body of `of`, called at `at`
    /// at known arguments, in a frame that binds `bound`: the frame of the
    /// call `t` where there is a term.
    fn known_body(
        &mut self,
        (of, term): (Callable, Option<TermRef<'m>>),
        (root, at): (TermRef<'m>, NodeRef),
        bound: BoundLocals<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(meaning) = self.declarative_call(of, &bound, at) {
            return meaning;
        }
        self.past_frames(at)?;
        if !self.work.take(1) {
            return Err(Why::from(NoValue::Past(fair_value::Bound::Work, at)));
        }
        match term {
            Some(t) => self.call_frame((Generic::from(of), t), None, bound, |s| s.meant(root, w)),
            None => self.callee(bound, |s| s.meant(root, w)),
        }
    }

    /// The meaning of a call of `of` at `bound`, where `of` is declarative
    /// and each argument is known whole, as the interpretation computes it.
    /// None where it is not such a call or the computation knows no value, or
    /// where it makes a call that a named rule says something of.
    fn declarative_call(
        &mut self,
        of: Callable,
        bound: &BoundLocals<'m, W>,
        at: NodeRef,
    ) -> Option<Meaning<'m, W>> {
        if !self.within.laws().declarative(of) || self.makes_a_named_call(of) {
            return None;
        }
        let mut args = Vec::with_capacity(bound.len());
        for (_, arg) in bound {
            let LocalBound::Value(arg) = arg else {
                return None;
            };
            args.push(arg.known_as()?);
        }
        self.computed_once(Once::Call(of, args.into()), at)
    }

    /// Whether the value of `of` rests on the call of another callable of which the rules
    /// that the goal is asked by say something.
    fn makes_a_named_call(&self, of: Callable) -> bool {
        let is_named = |one: Callable| {
            one != of && (self.in_place_of(one)).is_some_and(|rules| !rules.is_empty())
        };
        self.is_by_named() && self.model.bodies_reached(of).any(is_named)
    }

    /// The meaning of `once` as the interpretation computes it once,
    /// charged to the goal as reading it here would charge it: the bodies
    /// its own terms read, and those of each const and declared value it
    /// read that the session has not, so a goal's meaning is the same
    /// whichever goal computed it. None where the computation knows no
    /// value, which a computation opened past the frames' bound, as one in
    /// a cycle is, never does.
    pub(super) fn computed_once(&mut self, once: Once, at: NodeRef) -> Option<Meaning<'m, W>> {
        let within = self.within;
        let itself = match once {
            Once::Kept(kept) => Some(kept),
            Once::Call(..) => None,
        };
        let beneath = self.depth();
        // At a case, a call is computed where what it reads is noted.
        let case = self.case.clone().filter(|_| itself.is_none());
        let compute = |once: &Once| {
            let mut session = Interpreting::evaluating(within).at_case(case.clone());
            session.beneath = beneath;
            let mut evaluator = Evaluator::new(DesignStated);
            session.computing(once, &mut evaluator)
        };
        let computed = match &case {
            Some(case) => case.call(once, compute),
            None => within.computed_once(once, FRAMES.saturating_sub(beneath), compute),
        };
        self.deepest = self.deepest.max(beneath + computed.frames);
        let known = computed.known.as_ref()?;
        let mut bodies = computed.bodies;
        let mut owed = computed.kept.to_vec();
        if let Some(kept) = itself {
            owed.push((kept, bodies));
            bodies = 0;
        }
        owed.retain(|(kept, _)| !self.memo.charged.contains_key(kept));
        if !self
            .work
            .take(bodies + owed.iter().map(|(_, own)| own).sum::<usize>())
        {
            return Some(Err(Why::from(NoValue::Past(fair_value::Bound::Work, at))));
        }
        self.memo.charged.extend(owed);
        Some(Ok(Meant::of_known(known)))
    }

    /// What `once` computes in this session, which is opened for it alone.
    fn computing(&mut self, once: &Once, w: &mut W) -> Computed {
        let known = match once {
            Once::Call(of, args) => self.declarative_body(*of, args, w),
            Once::Kept(Kept::Const(of)) => self.const_known(*of, w),
            Once::Kept(Kept::Declared(of)) => {
                (self.declared_body(*of, w).ok()).and_then(|meant| meant.known_as())
            }
        };
        let charged: usize = self.memo.charged.values().sum();
        Computed {
            known,
            frames: self.deepest.saturating_sub(self.beneath),
            bodies: self.work.spent().saturating_sub(charged),
            kept: self
                .memo
                .charged
                .iter()
                .map(|(kept, own)| (*kept, *own))
                .collect(),
        }
    }

    /// What a call of `of` at `args` is known whole as.
    fn declarative_body(&mut self, of: Callable, args: &[KnownAs], w: &mut W) -> Option<KnownAs> {
        let body = self.model.bodies().sound(of)?;
        let bound = (body.params().into_iter().zip(args))
            .map(|(local, arg)| (local, LocalBound::Value(Meant::of_known(arg))))
            .collect();
        self.callee(bound, |s| s.meant(body.root(), w))
            .ok()?
            .known_as()
    }

    /// Why a call at `at` has no meaning where the frames are open past
    /// the bound.
    pub(super) fn past_frames(&mut self, at: NodeRef) -> Result<(), Why> {
        if self.is_past_frames() {
            return Err(Why::from(NoValue::Past(fair_value::Bound::Depth, at)));
        }
        Ok(())
    }

    /// The call of `of` at the known `args`, a definition's first the value it is of, with no
    /// term: what the check computes, else the meaning of its body with each parameter bound.
    pub(super) fn call_known(
        &mut self,
        of: Callable,
        args: &[Interim],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let none = || Why::Fault(fair_value::CheckerFault::MalformedTerm);
        let call = self.promised_call(of).ok_or_else(none)?;
        let wholes: Option<Vec<Value>> = args
            .iter()
            .map(|arg| arg.clone().into_whole().ok())
            .collect();
        let target = self.known_callable_target(of, wholes.as_deref(), Some(call.gives), at, w);
        let (params, root) = match target.ok_or_else(none)? {
            KnownTarget::Direct(meaning) => return meaning,
            KnownTarget::Body(params, root) => (params, root),
        };
        let bound = (params.into_iter().zip(args).zip(call.takes))
            .map(|((local, arg), ty)| (local, LocalBound::Value(Meant::known(arg.clone(), ty))))
            .collect();
        self.known_body((of, None), (root, at), bound, w)
    }

    /// The value of a call of the library native `function`, at the known
    /// `known`, reading this session through an evaluation.
    pub(super) fn native_call(
        &mut self,
        function: FnId,
        known: &[Value],
        at: NodeRef,
        w: &mut W,
    ) -> Evaluated {
        let args = leave_all(known)?;
        if let Some(case) = &self.case {
            case.read_into(&args);
        }
        let (within, model) = (self.within, self.model);
        let declared = model.handle::<kind::Fn>(function);
        let mut evaluation = Evaluation { session: self, w };
        within.native(declared, NativeCall::new(&args, at), &mut evaluation)
    }

    /// The value of a call of the core native `native`, at the known `known`,
    /// reading this session through an evaluation.
    pub(super) fn core_native_call(
        &mut self,
        native: CoreNative,
        known: &[Value],
        at: NodeRef,
        w: &mut W,
    ) -> Evaluated {
        let args = leave_all(known)?;
        let within = self.within;
        let mut evaluation = Evaluation { session: self, w };
        within.core_native(native, NativeCall::new(&args, at), &mut evaluation)
    }

    /// Exact sequence-theory encoding of `under(p, q)` when `p` is a known
    /// concrete path, holding where the computed op holds at `q`. The op
    /// reads a `q` other than `""` by `q` less its trailing slashes, which
    /// holds only as a prefix of `p`, so each `q` is `""`, or a prefix of
    /// `p` that ends in no slash (`"/"` for the empty one) followed by
    /// slashes, and the op is asked at each of those.
    fn under_known_path(
        &mut self,
        args: &Passed<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let [(_, first), (_, second)] = args.as_slice() else {
            return Ok(None);
        };
        let Some(Ok(EvalValue::Text(path))) = first.whole().map(|value| value.clone().leave())
        else {
            return Ok(None);
        };
        let model = self.model;
        let signed = model.signed();
        let under_at = |head: &str| {
            let args = [
                EvalValue::Text(path.clone()),
                EvalValue::Text(Box::from(head)),
            ];
            match Op::Under.value(&args, signed.names().symbols(), (signed.types(), ty), at) {
                Ok(EvalValue::Truth(holds)) => Some(holds),
                _ => None,
            }
        };
        let text_sort = self.sort_of(second.ty, w)?;
        let int_sort = w.int_sort();
        let q = self.value(second.clone(), w)?;
        let slash = w.text("/", &text_sort);
        let mut cases = Vec::new();
        let Some(empty_holds) = under_at("") else {
            return Ok(None);
        };
        if empty_holds {
            let empty = w.text("", &text_sort);
            cases.push(w.equal(q.clone(), empty, &text_sort));
        }
        let prefixes = (path.char_indices().map(|(end, _)| &path[..end])).chain([&*path]);
        for prefix in prefixes.filter(|prefix| !prefix.ends_with('/')) {
            let head = if prefix.is_empty() { "/" } else { prefix };
            match under_at(head) {
                Some(true) => {}
                Some(false) => continue,
                None => return Ok(None),
            }
            let char_len = i128::try_from(head.chars().count()).unwrap_or(i128::MAX);
            let len_term = w.number(fair_lang_base::Rational::from(char_len), &int_sort);
            let Some(q_len) = w.length(q.clone(), &int_sort) else {
                return Ok(None);
            };
            let Some(q_head) = w.take(q.clone(), len_term.clone(), &text_sort) else {
                return Ok(None);
            };
            let Some(tail) = w.drop(q.clone(), len_term.clone(), &text_sort) else {
                return Ok(None);
            };
            let long_enough = w.at_most(len_term, q_len, &int_sort);
            let head_val = w.text(head, &text_sort);
            let head_eq = w.equal(q_head, head_val, &text_sort);
            let lhs = w.concat(tail.clone(), slash.clone(), &text_sort);
            let rhs = w.concat(slash.clone(), tail, &text_sort);
            let tail_slashes = w.equal(lhs, rhs, &text_sort);
            cases.push(truths::all(vec![long_enough, head_eq, tail_slashes], w));
        }
        let holds = truths::any(cases, w);
        Ok(Some(Meant::answer_truth(holds, self.resolved(ty), w)?))
    }

    /// The meaning of a call of `function` at the known `known` the check
    /// computes, as a library native or a model function: none where it is
    /// neither, and its reason where it gives no value there.
    pub(super) fn known_call(
        &mut self,
        function: Callable,
        known: &[Value],
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Option<Meaning<'m, W>> {
        let Callable::Fn(of) = function else {
            return None;
        };
        let model = self.model;
        let how = model.vocab().given_fn(of)?;
        let value = match how {
            GivenFn::CoreNative(native) => self.core_native_call(native, known, at, w),
            GivenFn::Native { .. } => self.native_call(of, known, at, w),
            GivenFn::Model(read) if matches!(model.bodies().open(function), Ok(None)) => {
                let args: Vec<Interim> = known.iter().cloned().map(Interim::from).collect();
                return Some(self.model_call((of, read), &args, ty, w));
            }
            GivenFn::Model(_) | GivenFn::History(_) => return None,
        };
        Some(evaluated_meaning(value, ty))
    }

    /// That the step the goal is asked across makes a call of `callee`
    /// with the arguments `args`, or with any where none are written. Where
    /// a rule of a call the step makes names it to be made, it is that call
    /// itself, made or not. Elsewhere it is the domain's answer, tied
    /// outside a binder to every call the step makes, whatever rule records
    /// it and in whatever order.
    fn step_makes(
        &mut self,
        t: TermRef<'m>,
        callee: Callee,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let at = t.at();
        self.call_reads += 1;
        // A rule of a call the step makes says what more the call makes. A
        // law's body is closed, so it makes no call.
        let stated = (self.env.heads().map(|head| head.opens)).find(|opens| opens.is_body());
        let reading = (stated == Some(Opens::Callee)).then(|| self.head().reading);
        let is_named = matches!(
            reading,
            Some(super::session::CallReading::Make | super::session::CallReading::Chosen)
        );
        let written = if is_named {
            let mut head = self.head().clone();
            head.gave_of = OfCall::Named(head.site(at));
            self.reheaded(head, |s| s.call_args(args, w))?
        } else {
            self.call_args(args, w)?
        };
        let calling = CallAt::new(calling_of(self.model, AtTypes::any(callee)), at);
        let values = self.sorted_values(&written, w)?;
        // Read of no step, a call made is any truth.
        if self.plan().is_none() {
            let answer = w.made(calling, values);
            return Meant::answer_truth(answer, t.ty(), w);
        }
        let written: Vec<Meant<'m, W>> = written.into_iter().map(|(_, one)| one).collect();
        let types: Vec<TyId> = args.iter().map(|arg| arg.ty()).collect();
        let recorded = (self.layers())
            .flat_map(|layer| layer.made.iter())
            .any(|made| made.callee == callee);
        if let Some(reading) = reading {
            match reading {
                super::session::CallReading::Make | super::session::CallReading::Chosen => {
                    if let Some(made) =
                        self.record_named_call((t, callee, args), (&written, types), w)?
                    {
                        return Ok(made);
                    }
                }
                super::session::CallReading::Quantified(collection)
                    if !recorded && self.model.vocab().is_send(callee) =>
                {
                    let symbols = self.model.signed().names().symbols();
                    let unmade = fair_sema::model::flow::UnmadeSend::of(
                        args.first().copied(),
                        Some(collection),
                        symbols,
                    );
                    return Err(Why::QuantifiedSend(at, unmade));
                }
                super::session::CallReading::Listed(doer) => {
                    return self.list_makes(doer, (callee, at), &written, t.ty(), w);
                }
                super::session::CallReading::Quantified(_) => {
                    if let (now, Some(next)) = self.moments() {
                        let places: Vec<Option<Atom>> = args
                            .iter()
                            .map(|arg| self.arg_place_at(*arg, now))
                            .collect();
                        let ever = self.carried_stated(callee, at, &places);
                        self.note_unsettled(next, &ever);
                    }
                    if self.in_may.is_some() {
                        return Ok(super::forms::known_of(Value::Truth(true), t.ty()));
                    }
                }
                super::session::CallReading::Read => {}
            }
        }
        let answer = w.made(calling, values);
        let read = MadeRead {
            callee,
            args: written,
            answer: answer.clone(),
            at,
        };
        // While the step is taken the read waits for its calls; once taken,
        // or inside a binder whose terms are its own, it is tied to the calls
        // recorded now.
        if !self.inside() {
            if self.plan().is_some() {
                self.ensure_taking(w);
            }
            if let StepGiven::Taking(waiting) = &mut self.given {
                waiting.push(read);
                return Meant::answer_truth(answer, t.ty(), w);
            }
        }
        self.tie_made_read(&read, w);
        Meant::answer_truth(answer, t.ty(), w)
    }

    /// Records a call named by a callee rule (or collects its stated places in `may` mode).
    fn record_named_call(
        &mut self,
        (t, callee, args): (TermRef<'m>, Callee, &[TermRef<'m>]),
        (written, mut made_types): (&[Meant<'m, W>], Vec<TyId>),
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        if self.in_may.is_some() {
            self.collect_may_call((t, callee, args), w)?;
            return Ok(Some(super::forms::known_of(Value::Truth(true), t.ty())));
        }
        let at = t.at();
        let site = self.head().site(at);
        let own = Atom::of(AtomOf::Made(site.clone()));
        let own = self.atom(&own, t.ty(), at, w);
        // Of two members listed that are one term, a readback has the
        // first's call alone, and reads the other's by its arguments.
        let (now, Some(next)) = self.moments() else {
            return Ok(None);
        };
        let Ok(own) = own else {
            return Ok(None);
        };
        // A call is made only where its site is reached.
        let around = self.reach.iter().map(|(_, reach)| reach.truth().clone());
        let mut reached: Vec<W::Truth> = around.collect();
        reached.push(own.clone().into_truth(w)?);
        let holds = truths::all(reached, w);
        let at_types = self.call_types(callee, t);
        let mut made_args: Vec<Meaning<'m, W>> = written.iter().cloned().map(Ok).collect();
        let mut places: Vec<Option<Atom>> = args
            .iter()
            .map(|arg| self.arg_place_at(*arg, now))
            .collect();
        for (one, ty) in self.omitted_args((callee, &site, at), &at_types, made_args.len(), w)? {
            made_args.push(one.value);
            made_types.push(ty);
            places.push(one.place);
        }
        let made = MadeAt {
            callee,
            taken: Some(holds.clone()),
            args: made_args,
            types: made_types,
            gives_at: self.gives_at(callee, &at_types).types,
            site,
        };
        let named = self.named_call(made, (holds, at_types), places, (now, next));
        let layer = self.innermost_mut();
        layer.made.push(named.made.clone());
        layer.named.push(named);
        Ok(Some(own))
    }
}

/// What a library native reads of the session that calls it at known
/// arguments: the one adapter of a session to std's [`Evaluating`].
pub(super) struct Evaluation<'s, 'm, W: World<'m>> {
    pub(super) session: &'s mut Session<'m, W>,
    pub(super) w: &'s mut W,
}

impl<'m, W: World<'m>> Evaluation<'_, 'm, W> {
    fn defined(
        &mut self,
        of: fair_sema::form::Valued,
        at: NodeRef,
    ) -> Option<fair_value::Evaluated> {
        let Evaluation { session, w } = self;
        let opened = match session.model.bodies().open(of) {
            Ok(Some(opened)) => opened,
            Ok(None) => return None,
            Err(why) => return Some(Err(NoValue::Error(why.clone()))),
        };
        if session.is_past_frames() {
            return Some(Err(NoValue::Past(fair_value::Bound::Depth, at)));
        }
        let root = opened.root();
        let head = session.head().under(Opens::Callee);
        let meaning = session.framed(head, Vec::new(), |s| s.meant(root, w));
        let value = match meaning {
            Ok(meant) => match meant.known_part().cloned() {
                Some(known) => known.into_whole().and_then(Value::leave),
                None => Err(NoValue::Undecided(at)),
            },
            Err(why) => Err(why.no_value()),
        };
        Some(value)
    }
}

impl<'m, W: World<'m>> crate::library::Evaluating for Evaluation<'_, 'm, W> {
    fn follow(&mut self, value: &EvalValue, at: NodeRef) -> Option<fair_value::Evaluated> {
        let EvalValue::Node(holder) = value else {
            return None;
        };
        let declared = Sym::of_holder(*holder)?;
        let defined = fair_sema::form::Valued::of(declared).and_then(|of| self.defined(of, at));
        Some(defined.unwrap_or(Err(NoValue::Model(declared))))
    }

    fn edges<'v>(&self, edges: &'v [EvalValue]) -> Option<Vec<(&'v EvalValue, &'v EvalValue)>> {
        let (from, to) = self.session.model.vocab().edge_fields()?;
        if let Some(case) = &self.session.case {
            case.read_field(from);
            case.read_field(to);
        }
        (edges.iter())
            .map(|edge| Some((edge.field(from)?, edge.field(to)?)))
            .collect()
    }

    fn folders(&self) -> Option<crate::library::Folders<'_>> {
        self.session.within.folders()
    }

    fn delivered(&self) -> Option<&dyn crate::library::Delivered> {
        self.session.within.delivered()
    }
}

/// Whether a recursive call argument carries a known or structurally constructed
/// value that a match pattern can reduce.
fn is_structured_repr<'m, W: Theory<'m>>(arg: &Meant<'m, W>) -> bool {
    is_built(arg) || matches!(arg.held, super::session::Repr::Known(_))
}

/// Whether a recursive call argument carries its parts.
fn is_built<'m, W: Theory<'m>>(arg: &Meant<'m, W>) -> bool {
    matches!(
        arg.held,
        super::session::Repr::Made(..) | super::session::Repr::Listed(..)
    )
}

/// Whether `root` structurally matches on a parameter bound to a constructed or
/// known value, or on what it makes of a constructed one, avoiding spurious
/// unrolling triggered solely by literal accumulator/counter arguments (such as
/// `line_no = 1`).
fn has_reducible_recursive_arg<'m, W: Theory<'m>>(
    root: TermRef<'m>,
    bound: &BoundLocals<'m, W>,
    args: &Passed<'m, W>,
) -> bool {
    match root.form() {
        Form::Match(subjects, arms) => subjects.iter().enumerate().any(|(idx, subject)| {
            let tests_slot = arms.iter().any(|arm| {
                arm.pats.get(idx).is_some_and(|pat| {
                    !matches!(pat.form(), fair_terms::Pat::Wild | fair_terms::Pat::Bind(_))
                })
            });
            if !tests_slot {
                return false;
            }
            let given = |local: LocalRef<'m>, reduces: fn(&Meant<'m, W>) -> bool| {
                (bound.iter()).any(|(param, val)| {
                    *param == local && matches!(val, LocalBound::Value(meant) if reduces(meant))
                })
            };
            match subject.form() {
                Form::Local(local) => given(local, is_structured_repr),
                _ => subject.descendants().into_iter().any(
                    |part| matches!(part.form(), Form::Local(local) if given(local, is_built)),
                ),
            }
        }),
        _ => args.iter().any(|(_, arg)| is_built(arg)),
    }
}

macro_rules! theory_dispatch {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
        /// The domain's theory of the native `op` at `values`, of `sort`: none
        /// where the domain has none, or the values are not its arguments.
        pub(super) fn by_theory<'m, W: super::theory::CoreNatives<'m>>(
            op: Op,
            values: &[W::Value],
            sort: &W::Sort,
            w: &mut W,
        ) -> Option<W::Value> {
            match op {
                $( Op::$variant => {
                    let [$first, $($rest),*] = values else {
                        return None;
                    };
                    super::theory::CoreNatives::$method(w, $first.clone(), $($rest.clone(),)* sort)
                } )*
            }
        }
    };
}

fair_terms::with_computations!(theory_dispatch);
