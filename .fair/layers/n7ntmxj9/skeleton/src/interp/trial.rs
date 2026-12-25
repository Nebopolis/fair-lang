//! A rule under a function or a definition, or a rule on the op a
//! definition defines, asked of every input: the function's value read as
//! the rule's `result` or `answer`, each input read once by both. A
//! definition with no body is its rules' value at each input, as at a
//! call of it.

use std::collections::BTreeSet;

use fair_syntax::NodeRef;

use fair_names::symbols::{AnswerId, Callable, Group as _, RuleId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, Promised, Under, kind};
use fair_sema::model::handles::Graded as _;
use fair_sema::term::Contract;
use fair_terms::{LocalRef, ReadBy, TermRef};
use fair_types::kind::TyId;
use fair_types::provide::Provisions;

use super::atom::{Atom, AtomOf};
use super::handles::{Given, GivenOf, Unmeant, Why};
use super::machine::opened_body;
use super::session::{BoundLocals, Interpreting, LocalBound, Meaning, Standing, Truthful};
use super::theory::World;

/// Active structural induction context for a rule under a recursive function
/// or mutual-recursion SCC.
#[derive(Clone, Debug)]
pub(super) struct Inducting {
    pub(super) of: Callable,
    pub(super) rule: RuleId,
    pub(super) scc: BTreeSet<Callable>,
}

/// The question of one rule over every input of one function or definition.
#[derive(Clone, Debug)]
pub struct Trial<'m> {
    params: Vec<TrialParam<'m>>,
    /// What the rule reads as the function's value.
    gives: Gives<'m>,
    /// The rule, or the law's body where the function is a law.
    rule: ClaimRule<'m>,
    /// The node of what the rule states.
    at: NodeRef,
    /// The rule's `result` or `answer`, where it reads it.
    result: Option<LocalRef<'m>>,
    /// The definition whose op the rule is on, where it is on one.
    on_op: Option<AnswerId>,
    /// The function, rule, and mutual-recursion SCC where the rule is asked of
    /// every input and holds at each recursive call within the SCC.
    inducting: Option<Inducting>,
}

/// One input of the function or the definition a rule is asked of.
#[derive(Clone, Debug)]
struct TrialParam<'m> {
    /// The symbol the domain's value of it is read by: the parameter's,
    /// or that of the local the definition binds.
    symbol: Sym,
    ty: TyId,
    /// Its local in the body, and in the rule where the rule reads it.
    locals: [Option<LocalRef<'m>>; 2],
    /// The provisions the rule reads it through as a value of the interface
    /// the body's provider provides, where it does: `this` in a rule on the op.
    provided: Option<Provisions>,
}

/// What a trial asks of a function's inputs: a rule's contract, or a law's
/// own body.
#[derive(Clone, Copy, Debug)]
enum ClaimRule<'m> {
    Contract(Contract<'m>),
    Body(TermRef<'m>),
}

/// What a rule asked of a function or a definition reads as its value: its
/// body's, or, for a definition with no body, a value of which its own
/// rules hold.
#[derive(Clone, Debug)]
enum Gives<'m> {
    /// Its body's value.
    Body(TermRef<'m>),
    /// A definition with no body.
    Unbodied(Unbodied<'m>),
}

impl<'m> Gives<'m> {
    /// The body's value, none for a definition with no body.
    const fn as_body(&self) -> Option<TermRef<'m>> {
        todo!()
    }
}

/// A definition with no body, read by its own rules: they hold of its
/// value at every input, as at a call of it.
#[derive(Clone, Debug)]
struct Unbodied<'m> {
    /// The definition.
    of: AnswerId,
    /// Its first rule's `this` and `input`.
    params: Box<[LocalRef<'m>]>,
    /// Its first rule's `answer`.
    answer: LocalRef<'m>,
    /// Each of its rules, with its `this` and `input`, and its `answer`.
    rules: Vec<(Contract<'m>, Box<[LocalRef<'m>]>, Option<LocalRef<'m>>)>,
}

impl<'m> Unbodied<'m> {
    /// The definition `of`, which has no body, read by what each call of
    /// it assumes.
    fn of(model: &'m Modelled, of: AnswerId) -> Result<Unbodied<'m>, Why> {
        todo!()
    }
}

/// What a trial's claim reads: the locals of each input in the rule, the
/// rule or law body, its node, its `result` and the definition whose op it
/// is on.
struct Claimed<'m> {
    in_rule: Vec<Option<LocalRef<'m>>>,
    rule: ClaimRule<'m>,
    at: NodeRef,
    result: Option<LocalRef<'m>>,
    on_op: Option<AnswerId>,
}

impl<'m> Trial<'m> {
    /// The trial of `under`'s function's inputs, which the function's body
    /// assumes at each call of itself on a shorter value.
    ///
    /// # Errors
    /// Why the trial has no meaning: a function with no body and no rule to
    /// read it by, an error.
    pub fn of_under(under: Under<'m>) -> Result<Trial<'m>, Unmeant<'m>> {
        todo!()
    }

    /// The trial of `promised`'s definition's inputs, which reads `this` through
    /// the provisions of the definition's provider, and `input`. A writing
    /// definition is asked across its call instead, by a session of its own.
    ///
    /// # Errors
    /// As [`Trial::of_under`], and where the definition's provider provides
    /// nothing.
    pub fn of_promised(promised: Promised<'m>) -> Result<Trial<'m>, Unmeant<'m>> {
        todo!()
    }

    /// The trial of the law `law` states: its body is true of every input.
    ///
    /// # Errors
    /// Why the trial has no meaning, as [`Trial::of_under`].
    pub fn of_law(law: Declared<'m, kind::Fn>) -> Result<Trial<'m>, Unmeant<'m>> {
        todo!()
    }

    /// The trial of `function`, the rule it asks read by `claim` from the
    /// function's value and the locals of its inputs.
    fn by(
        model: &'m Modelled,
        function: Callable,
        claim: impl FnOnce(&Gives<'m>, &[LocalRef<'m>]) -> Result<Claimed<'m>, Why>,
    ) -> Result<Trial<'m>, Why> {
        todo!()
    }
}

impl Trial<'_> {
    /// Each input, by the symbol the domain's value of it is read by, with
    /// its type.
    pub(super) fn params(&self) -> impl Iterator<Item = (Sym, TyId)> + '_ {
        todo!()
    }

    /// The node of what the rule states.
    pub(super) fn at(&self) -> NodeRef {
        todo!()
    }
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// That the rule of `trial` holds at its inputs, and the function's
    /// value there, as the rule reads it as `result`.
    pub(super) fn trial_outcome(
        &mut self,
        trial: &Trial<'m>,
        w: &mut W,
    ) -> (W::Truth, Meaning<'m, W>) {
        todo!()
    }

    /// That the rule of `trial` holds, with `result` the function's value
    /// read in the goal's own frame, so an input both read is one value,
    /// and each input a value of its own of what its type asks.
    fn rule_at(
        &mut self,
        trial: &Trial<'m>,
        result: LocalBound<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    fn rule_read_at(
        &mut self,
        trial: &Trial<'m>,
        result: LocalBound<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// The value of a definition with no body at the trial's inputs: a
    /// value of its own, of which each of its rules is given, as a call of
    /// it gives them.
    fn contracted(&mut self, contract: &Unbodied<'m>, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }
}

/// The atom a trial's input is read by: a local of its own, by the input's
/// symbol.
pub(super) fn input_atom(symbol: Sym) -> Atom {
    todo!()
}
