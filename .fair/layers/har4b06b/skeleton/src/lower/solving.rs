//! The operations on the solver's values: one theory operation each, at
//! the sort the interpreter hands it, a value whose term failed giving its reason on.

use fair_interp::interp::handles::{ArmAt, PartAt, Token, Unmeant};
use fair_interp::interp::theory::{Readout, Sorts, Theory};
use fair_lang_base::Rational;
use fair_solve::{
    AnyS, AnySort, BoolS, Collection, Engine, FnSym, MapS, MapSort, Number, SeqS, SeqSort, SetS,
    SetSort, Sort as SolverSort, Sorted, Sx, Term,
};
use fair_value::EvalValue;

use super::{Lowered, NoTerm, SolverKey, Solving, Sort, Source, Truth, Value};

/// A value of an opaque sort the interpreter wrote: one constant of the sort, distinct
/// from every other the domain wrote of it, read back as the token it is.
#[derive(Debug)]
pub(crate) struct Reflected<'m, 's> {
    /// The solver's sort it is of.
    pub(crate) sort: AnySort<'s>,
    /// What the interpreter wrote.
    pub(crate) token: Token<'m>,
    /// Its constant.
    pub(crate) term: Sx<'s, AnyS>,
}

impl<'m, 's> Solving<'m, '_, 's> {
    /// Each value's term, or the first reason one has none.
    pub(super) fn lowered(values: Vec<Value<'m, 's>>) -> Result<Vec<Lowered<'m, 's>>, NoTerm<'m>> {
        todo!()
    }

    /// A term of `sort` the domain makes of its own: an application of a
    /// function made for it alone to the members the binders around bind,
    /// none outside a binder.
    pub(super) fn own_term(&mut self, sort: SolverSort<'s>) -> Result<Term<'s>, NoTerm<'m>> {
        todo!()
    }

    /// A function of `sort` made for the domain alone, which takes the
    /// members the binders around bind and then arguments of the sorts
    /// `more`, with those members.
    pub(super) fn own_function(
        &mut self,
        more: &[SolverSort<'s>],
        sort: SolverSort<'s>,
    ) -> (FnSym<'s>, Vec<Term<'s>>) {
        todo!()
    }

    /// A value of `sort` the domain makes of its own.
    pub(super) fn own(&mut self, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    /// The members of a collection value, as a set.
    pub(super) fn members_of(&mut self, of: &Lowered<'m, 's>) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        todo!()
    }

    /// Two numbers, or the first reason one has none.
    fn pair(a: Value<'m, 's>, b: Value<'m, 's>) -> Result<(Number<'s>, Number<'s>), NoTerm<'m>> {
        todo!()
    }

    /// The whole numbers from `low` to `high`, a set of members of `member`:
    /// the solver's range of ints, else a fresh set each member of which
    /// lies between the ends.
    pub(super) fn range_set(
        &mut self,
        low: &Lowered<'m, 's>,
        high: &Lowered<'m, 's>,
        member: &Sort<'m, 's>,
    ) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        todo!()
    }
}

impl<'m, 's> Theory<'m> for Solving<'m, '_, 's> {
    type Value = Value<'m, 's>;
    type Truth = Truth<'m, 's>;

    fn answered(&self, _: &Value<'m, 's>) -> Readout<EvalValue> {
        todo!()
    }

    fn answered_truth(&self, truth: &Truth<'m, 's>) -> Readout<bool> {
        todo!()
    }

    fn truth_of(&mut self, holds: bool) -> Truth<'m, 's> {
        todo!()
    }

    fn number(&mut self, n: Rational, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn text(&mut self, text: &str, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn finite(&mut self, sort: &Sort<'m, 's>, arm: ArmAt<'m>) -> Value<'m, 's> {
        todo!()
    }

    fn opaque(&mut self, sort: &Sort<'m, 's>, token: Token<'m>) -> Value<'m, 's> {
        todo!()
    }

    fn as_value(&mut self, t: Truth<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn as_truth(&mut self, v: Value<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn not(&mut self, a: Truth<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn and(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn or(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn implies(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn iff(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn equal(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn less(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn at_most(
        &mut self,
        a: Value<'m, 's>,
        b: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    fn add(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn sub(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn mul(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    /// A quotient by a divisor that is not known is a function of the two,
    /// which std's laws of quotients describe.
    fn div(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn neg(&mut self, a: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn union(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn inter(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn without(
        &mut self,
        a: Value<'m, 's>,
        b: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn concat(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn subset(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, _: &Sort<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn member(&mut self, v: Value<'m, 's>, of: Value<'m, 's>, _: &Sort<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    fn list(&mut self, sort: &Sort<'m, 's>, items: Vec<Value<'m, 's>>) -> Value<'m, 's> {
        todo!()
    }

    fn set(&mut self, sort: &Sort<'m, 's>, items: Vec<Value<'m, 's>>) -> Value<'m, 's> {
        todo!()
    }

    /// A known map is one term of its own: it has exactly these keys and
    /// holds each pair's value at its key.
    fn map(
        &mut self,
        sort: &Sort<'m, 's>,
        pairs: Vec<(Value<'m, 's>, Value<'m, 's>)>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn empty_map(&mut self, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }

    fn range(
        &mut self,
        low: Value<'m, 's>,
        high: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn make(
        &mut self,
        sort: &Sort<'m, 's>,
        arm: ArmAt<'m>,
        parts: Vec<Value<'m, 's>>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn part(
        &mut self,
        v: Value<'m, 's>,
        part: PartAt<'m>,
        sort: &Sort<'m, 's>,
        part_sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn is_arm(&mut self, v: Value<'m, 's>, arm: ArmAt<'m>, sort: &Sort<'m, 's>) -> Truth<'m, 's> {
        todo!()
    }

    /// An int as a ratio stands where a ratio is asked. A provider's value
    /// as its interface's is the application of a function of its own.
    fn inject(
        &mut self,
        v: Value<'m, 's>,
        from: &Sort<'m, 's>,
        to: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The whole part of a ratio is a function of it, given to be at most
    /// the ratio and less than one below it.
    fn whole_part(
        &mut self,
        v: Value<'m, 's>,
        ratio: &Sort<'m, 's>,
        int: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The first case that holds, as an `ite` chain over the cases in order,
    /// which ends in the last case where they cover and else in a value of
    /// its own.
    fn choose(
        &mut self,
        sort: &Sort<'m, 's>,
        cases: Vec<(Truth<'m, 's>, Value<'m, 's>)>,
        covers: bool,
    ) -> Value<'m, 's> {
        todo!()
    }

    fn failed(&mut self, why: Unmeant<'m>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        todo!()
    }
}
