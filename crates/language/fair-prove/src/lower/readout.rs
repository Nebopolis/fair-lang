//! A model the solver found, read: the values it gives the domain's
//! terms as evaluation's, for the interpreter to read back over its session, and the
//! read no rule of the step states that two models of the same inputs
//! give two values.

use fair_interp::interp::handles::{OpaqueSort, ReadOpen};
use fair_interp::interp::readback::FoundModel;
use fair_solve::{AnyS, AnySort, Model, Sx, Term};
use fair_value::EvalValue;

use super::{NoTerm, SolverKey, Solving, Truth, Value};

/// A model the solver found, with the domain that made its terms.
#[derive(Clone, Copy)]
pub(crate) struct ModelRead<'r, 'm, 'e, 's> {
    solving: &'r Solving<'m, 'e, 's>,
    model: &'r Model<'s>,
}

/// What `read` gives: none where the read is only undecided, and the
/// solver's or the checker's fault as the error.
fn kept<'m, T, E: Into<NoTerm<'m>>>(read: Result<T, E>) -> Result<Option<T>, NoTerm<'m>> {
    match read.map_err(Into::<NoTerm<'m>>::into) {
        Ok(read) => Ok(Some(read)),
        Err(NoTerm::Undecided(_)) => Ok(None),
        Err(why @ (NoTerm::Faulted(_) | NoTerm::Failed(_))) => Err(why),
    }
}

impl<'r, 'm, 'e, 's> ModelRead<'r, 'm, 'e, 's> {
    /// The model `model` of `solving`'s terms.
    pub(crate) const fn of(solving: &'r Solving<'m, 'e, 's>, model: &'r Model<'s>) -> Self {
        ModelRead { solving, model }
    }

    /// The value the model gives `term`, none where it is only undecided.
    fn given(&self, term: Term<'s>) -> Result<Option<fair_solve::Value>, NoTerm<'m>> {
        kept(self.solving.engine.value(self.model, term))
    }

    /// Whether the model holds `truth`; none where it has no truth, and
    /// the fault where reading it met one.
    fn truth(&self, truth: &Truth<'m, 's>) -> Result<Option<bool>, NoTerm<'m>> {
        let Ok(truth) = truth else {
            return Ok(None);
        };
        kept(self.solving.engine.read(self.model, *truth))
    }

    /// Whether the model holds `truth`; none where it has no truth.
    pub(crate) fn holds(&self, truth: &Truth<'m, 's>) -> Option<bool> {
        self.truth(truth).ok().flatten()
    }

    /// The value the model gives `value`, as evaluation's; none where it
    /// has none.
    ///
    /// # Errors
    /// The solver's or the checker's fault reading it.
    pub(crate) fn value(&self, value: &Value<'m, 's>) -> Result<Option<EvalValue>, NoTerm<'m>> {
        let Ok(value) = value else {
            return Ok(None);
        };
        let Some(given) = self.given(value.term())? else {
            return Ok(None);
        };
        value
            .sort()
            .read_back(&given, &self.solving.layouts, Some(self))
    }

    /// The value of the opaque sort `sort` that `held`, a value the model
    /// gives, is: the token of the constant the domain wrote that has it,
    /// else the sort's value at its place among the model's values of the
    /// sort that no constant written has.
    ///
    /// # Errors
    /// The solver's fault reading a value.
    pub(super) fn opaque(
        &self,
        sort: AnySort<'s>,
        of: OpaqueSort<'m>,
        held: &fair_solve::Value,
    ) -> Result<Option<EvalValue>, NoTerm<'m>> {
        let mut known = Vec::new();
        for one in self.solving.reflected.iter().filter(|one| one.sort == sort) {
            let Some(there) = self.given(Term::from(one.term))? else {
                continue;
            };
            if there == *held {
                return Ok(Some(one.token.read_back()));
            }
            known.push(there);
        }
        let mut each: Vec<fair_solve::Value> = Vec::new();
        for (_, term) in &self.solving.entities {
            let Ok(of_sort) = term.narrow::<Sx<'s, AnyS>>() else {
                continue;
            };
            if of_sort.sorted() != sort {
                continue;
            }
            let Some(there) = self.given(*term)? else {
                continue;
            };
            if !known.contains(&there) && !each.contains(&there) {
                each.push(there);
            }
        }
        let nth = each
            .iter()
            .position(|one| one == held)
            .unwrap_or(each.len());
        let nth = u32::try_from(nth).map_err(|_| super::Fault::Misformed)?;
        Ok(of.token(nth))
    }

    /// The first entity a call of the step wrote, of those `cone` reads, that
    /// this model and `other`, of the same inputs, give two values, as the
    /// read no rule of the step states.
    ///
    /// # Errors
    /// The solver's fault reading a value.
    pub(super) fn left_open(
        &self,
        other: &Model<'s>,
        cone: &[Term<'s>],
    ) -> Result<Option<ReadOpen<'m>>, NoTerm<'m>> {
        let other = ModelRead::of(self.solving, other);
        let read = self.solving.engine.reads(cone);
        for (nth, (entity, term)) in self.solving.entities.iter().enumerate() {
            let key = u32::try_from(nth).map(SolverKey::Entity);
            let key = key.map_err(|_| super::Fault::Misformed)?;
            if !entity.is_written() || !read.contains(&&key) {
                continue;
            }
            if self.given(*term)? != other.given(*term)? {
                return Ok(entity.unstated());
            }
        }
        Ok(None)
    }
}

/// A model as the interpreter reads it back, keeping the first fault a read met.
pub(crate) struct SolverModel<'r, 'm, 'e, 's> {
    read: ModelRead<'r, 'm, 'e, 's>,
    fault: Option<NoTerm<'m>>,
}

impl<'r, 'm, 'e, 's> SolverModel<'r, 'm, 'e, 's> {
    /// The model `read` reads, with no fault met yet.
    pub(crate) const fn of(read: ModelRead<'r, 'm, 'e, 's>) -> Self {
        SolverModel { read, fault: None }
    }

    /// The first fault a read of it met.
    pub(crate) fn fault(self) -> Option<NoTerm<'m>> {
        self.fault
    }

    /// What `read` gives, none where it met a fault, which it keeps if it
    /// is the first.
    fn first<T>(&mut self, read: Result<Option<T>, NoTerm<'m>>) -> Option<T> {
        match read {
            Ok(read) => read,
            Err(why) => {
                self.fault.get_or_insert(why);
                None
            }
        }
    }
}

impl<'m, 'e, 's> FoundModel<'m, Solving<'m, 'e, 's>> for SolverModel<'_, 'm, 'e, 's> {
    fn value(&mut self, value: &Value<'m, 's>) -> Option<EvalValue> {
        let read = self.read.value(value);
        self.first(read)
    }

    fn truth(&mut self, truth: &Truth<'m, 's>) -> Option<bool> {
        let read = self.read.truth(truth);
        self.first(read)
    }
}
