//! The sorts of the solver's domain: one [`Encoding`] for each type the interpreter
//! folds, and one [`DataFamily`] for each declaration of data.

use std::rc::Rc;

use fair_interp::interp::handles::{DataShape, DeclaredData, Enumerated, OpaqueSort, Unmeant};
use fair_interp::interp::theory::Sorts;
use fair_solve::AnySort;

use super::{DataFamily, Encoding, NoTerm, Solving, Sort};

/// A data sort whose parts the interpreter has not laid out yet. Only
/// [`Sorts::data_sort`] makes one, and [`Sorts::lay_out`] takes it, so each
/// sort is laid out once.
#[derive(Debug)]
pub(crate) struct Unlaid<'s>(Option<AnySort<'s>>);

impl<'m, 's> Solving<'m, '_, 's> {
    /// The family of `declared` over the opaque sorts `params`.
    fn family_of(
        &mut self,
        declared: &DeclaredData<'m>,
        params: &[Sort<'m, 's>],
    ) -> Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>> {
        todo!()
    }

    /// The data sort of `family` at `args`.
    fn data_at(
        &mut self,
        family: &Rc<DataFamily<'m, 's>>,
        args: &[Sort<'m, 's>],
    ) -> Result<(Sort<'m, 's>, AnySort<'s>), NoTerm<'m>> {
        todo!()
    }
}

impl<'m, 's> Sorts<'m> for Solving<'m, '_, 's> {
    type Sort = Sort<'m, 's>;
    type Family = Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>>;
    type Unlaid = Unlaid<'s>;

    fn truth_sort(&mut self) -> Sort<'m, 's> {
        todo!()
    }

    fn int_sort(&mut self) -> Sort<'m, 's> {
        todo!()
    }

    fn ratio_sort(&mut self) -> Sort<'m, 's> {
        todo!()
    }

    fn text_sort(&mut self) -> Sort<'m, 's> {
        todo!()
    }

    fn list_sort(&mut self, of: &Sort<'m, 's>) -> Sort<'m, 's> {
        todo!()
    }

    fn set_sort(&mut self, of: &Sort<'m, 's>) -> Sort<'m, 's> {
        todo!()
    }

    fn map_sort(&mut self, key: &Sort<'m, 's>, held: &Sort<'m, 's>) -> Sort<'m, 's> {
        todo!()
    }

    fn finite_sort(&mut self, of: Enumerated<'m>) -> Sort<'m, 's> {
        todo!()
    }

    fn family(
        &mut self,
        of: DeclaredData<'m>,
        params: &[Sort<'m, 's>],
    ) -> Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>> {
        todo!()
    }

    fn define(
        &mut self,
        of: &Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>>,
        parts: DataShape<'m, Sort<'m, 's>>,
    ) -> Result<(), Sort<'m, 's>> {
        todo!()
    }

    fn data_sort(
        &mut self,
        of: &Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>>,
        args: &[Sort<'m, 's>],
    ) -> (Sort<'m, 's>, Unlaid<'s>) {
        todo!()
    }

    fn lay_out(&mut self, sort: Unlaid<'s>, parts: DataShape<'m, Sort<'m, 's>>) {
        todo!()
    }

    fn opaque_sort(&mut self, of: OpaqueSort<'m>) -> Sort<'m, 's> {
        todo!()
    }

    fn failed_sort(&mut self, why: Unmeant<'m>) -> Sort<'m, 's> {
        todo!()
    }
}
