//! A data family as the solver holds it: its sort at its own parameters,
//! the function families that read each part and tell its arms apart, and
//! its data, declared by the parts the interpreter defines. And the function
//! families the domain states its own operations by.

use std::cell::OnceCell;
use std::num::NonZeroU32;

use fair_interp::interp::handles::{ArmAt, DataShape, DeclaredData};
use fair_solve::{
    AnySort, BoolS, Data, Engine, Family, FinSort, FnSym, Sort as SolverSort, Sx, Term,
};

use super::{Fault, NoTerm, SolverKey, Sort};

/// One declaration of data, as the solver holds it at every list of sorts
/// put for its parameters.
#[derive(Debug)]
pub(crate) struct DataFamily<'m, 's> {
    /// Its sort at its own parameters.
    at_params: AnySort<'s>,
    /// The function family of the tag, where it has more than one arm.
    tag: Option<Family<'s>>,
    /// The finite sort the tag gives, where it has more than two arms.
    tags: Option<FinSort<'s>>,
    /// Each arm's handle and part count, in order.
    arms: Box<[(ArmAt<'m>, usize)]>,
    /// The function family of each part of each arm, in order.
    parts: Vec<Vec<Family<'s>>>,
}

impl<'m, 's> DataFamily<'m, 's> {
    /// The family `declared` states, of the sort `at_params`.
    pub(crate) fn of(
        engine: &mut Engine<'s, SolverKey>,
        at_params: AnySort<'s>,
        declared: &DeclaredData<'m>,
    ) -> DataFamily<'m, 's> {
        todo!()
    }

    /// Each arm's handle and part count, in order.
    pub(crate) fn arms(&self) -> &[(ArmAt<'m>, usize)] {
        todo!()
    }

    /// Declares its data: what a value of it is made of, by the parts of
    /// its arms at its own parameters.
    ///
    /// # Errors
    /// A part's sort has no meaning, or the solver refuses the data.
    pub(crate) fn declare(
        &self,
        engine: &mut Engine<'s, SolverKey>,
        shape: &DataShape<'m, Sort<'m, 's>>,
    ) -> Result<(), NoTerm<'m>> {
        todo!()
    }

    /// Its sort at `args` put for its parameters, its own where it has none.
    ///
    /// # Errors
    /// An argument's sort has no meaning, or the solver refuses it.
    pub(crate) fn at(
        &self,
        engine: &mut Engine<'s, SolverKey>,
        args: &[SolverSort<'s>],
    ) -> Result<AnySort<'s>, NoTerm<'m>> {
        todo!()
    }

    /// The function family of part `part` of arm `arm`.
    pub(crate) fn part(&self, arm: u32, part: usize) -> Option<Family<'s>> {
        todo!()
    }

    /// That `value`, of the sort `own` of this family at some arguments, is
    /// of the arm at place `arm`.
    ///
    /// # Errors
    /// The arm is none of the family's, or the solver refuses the read.
    pub(crate) fn is_arm(
        &self,
        engine: &mut Engine<'s, SolverKey>,
        own: AnySort<'s>,
        value: Term<'s>,
        arm: u32,
    ) -> Result<Sx<'s, BoolS>, NoTerm<'m>> {
        todo!()
    }
}

/// The function families the domain states its own operations by: one
/// each, so a law whose trigger applies one matches every application.
#[derive(Default)]
pub(crate) struct Families<'s> {
    /// The quotient of two numbers whose divisor is not known.
    pub(crate) quotient: OnceCell<Family<'s>>,
    /// That one value comes before another, as the evaluator orders them.
    pub(crate) before: OnceCell<Family<'s>>,
    /// A provider's value read as its interface's.
    pub(crate) inject: OnceCell<Family<'s>>,
    /// The greatest int not above a ratio.
    pub(crate) whole_part: OnceCell<Family<'s>>,
    /// The sum of a numeric list's elements.
    pub(crate) list_sum: OnceCell<Family<'s>>,
    /// Every tuple of elements of a collection, as a count over several
    /// variables ranges over them.
    pub(crate) all_tuples: OnceCell<Family<'s>>,
    /// The tuples of places of a list whose elements a set of tuples holds.
    pub(crate) placed_tuples: OnceCell<Family<'s>>,
}
