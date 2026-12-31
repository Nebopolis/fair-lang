//! A data family as the solver holds it: its sort at its own parameters,
//! the function families that read each part and tell its arms apart, and
//! its data, declared by the parts the interpreter defines. And the function
//! families the domain states its own operations by.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::num::NonZeroU32;

use fair_interp::interp::handles::{ArmAt, DataShape, DeclaredData, ProvidedAt};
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
        let arms: Box<[(ArmAt<'m>, usize)]> = declared.arms().collect();
        let count = arms.len();
        let tag = (count > 1).then(|| engine.family());
        let tags = u32::try_from(count)
            .ok()
            .filter(|count| *count > 2)
            .and_then(NonZeroU32::new)
            .map(|count| engine.finite_sort(count));
        let parts = arms
            .iter()
            .map(|(_, count)| (0..*count).map(|_| engine.family()).collect())
            .collect();
        DataFamily {
            at_params,
            tag,
            tags,
            arms,
            parts,
        }
    }

    /// Each arm's handle and part count, in order.
    pub(crate) fn arms(&self) -> &[(ArmAt<'m>, usize)] {
        &self.arms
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
        let own = SolverSort::from(self.at_params);
        let mut variants: Vec<Vec<FnSym<'s>>> = Vec::with_capacity(self.parts.len());
        for ((_, parts), families) in shape.arms().zip(&self.parts) {
            let mut reads = Vec::with_capacity(parts.len());
            for ((_, held), family) in parts.iter().zip(families) {
                let result = held.solver(engine)?;
                reads.push(engine.function(*family, &[own], result));
            }
            variants.push(reads);
        }
        let tag = self.tag;
        let data = match (variants.len(), tag, self.tags) {
            (1, ..) => Data::Record(variants.pop().ok_or(Fault::Misformed)?),
            (2, Some(tag), _) => {
                let tag = engine.function(tag, &[own], BoolS);
                let [first, second] =
                    <[Vec<FnSym<'s>>; 2]>::try_from(variants).map_err(|_| Fault::Misformed)?;
                Data::Either {
                    tag,
                    variants: [first, second],
                }
            }
            (_, Some(tag), Some(tags)) => Data::Tagged {
                tag: engine.function(tag, &[own], tags),
                variants,
            },
            _ => return Err(Fault::Misformed.into()),
        };
        engine.data(self.at_params, &data)?;
        Ok(())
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
        if args.is_empty() {
            return Ok(self.at_params);
        }
        Ok(engine.data_at(self.at_params, args)?)
    }

    /// The function family of part `part` of arm `arm`.
    pub(crate) fn part(&self, arm: u32, part: usize) -> Option<Family<'s>> {
        let arm = usize::try_from(arm).ok()?;
        self.parts.get(arm)?.get(part).copied()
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
        let place = usize::try_from(arm).map_err(|_| Fault::Misformed)?;
        let count = self.parts.len();
        if place >= count {
            return Err(Fault::Misformed.into());
        }
        let Some(tag) = self.tag else {
            return Ok(engine.truth(true));
        };
        let own = SolverSort::from(own);
        match self.tags {
            None => {
                let which = engine.function(tag, &[own], BoolS);
                let which = engine.apply(which, &[value])?;
                Ok(if place == 0 { engine.not(which) } else { which })
            }
            Some(tags) => {
                let which = engine.function(tag, &[own], tags);
                let which = engine.apply(which, &[value])?;
                let at = tags.value(arm).ok_or(Fault::Misformed)?;
                Ok(engine.is(which, at)?)
            }
        }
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
    /// A provider's value read as its interface's, one for each type it is read at.
    pub(crate) provide: BTreeMap<ProvidedAt, Family<'s>>,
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
