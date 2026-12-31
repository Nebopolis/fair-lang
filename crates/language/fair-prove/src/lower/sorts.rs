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
        let mut own = Vec::with_capacity(params.len());
        for param in params {
            own.push(AnySort::try_from(param.solver(self.engine)?)?);
        }
        let key = self.own_key();
        let at_params = self.engine.data_family(key, &own)?;
        if declared.is_optional() {
            self.engine.set_apart(at_params);
        }
        if declared.is_union() {
            self.engine.set_union(at_params);
        }
        Ok(Rc::new(DataFamily::of(self.engine, at_params, declared)))
    }

    /// The data sort of `family` at `args`.
    fn data_at(
        &mut self,
        family: &Rc<DataFamily<'m, 's>>,
        args: &[Sort<'m, 's>],
    ) -> Result<(Sort<'m, 's>, AnySort<'s>), NoTerm<'m>> {
        let mut sorts = Vec::with_capacity(args.len());
        for arg in args {
            sorts.push(arg.solver(self.engine)?);
        }
        let sort = family.at(self.engine, &sorts)?;
        Ok((
            Rc::new(Encoding::Data {
                sort,
                family: Rc::clone(family),
            }),
            sort,
        ))
    }
}

impl<'m, 's> Sorts<'m> for Solving<'m, '_, 's> {
    type Sort = Sort<'m, 's>;
    type Family = Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>>;
    type Unlaid = Unlaid<'s>;

    fn truth_sort(&mut self) -> Sort<'m, 's> {
        Rc::new(Encoding::Truth)
    }

    fn int_sort(&mut self) -> Sort<'m, 's> {
        Rc::new(Encoding::Int)
    }

    fn ratio_sort(&mut self) -> Sort<'m, 's> {
        Rc::new(Encoding::Ratio)
    }

    fn text_sort(&mut self) -> Sort<'m, 's> {
        Rc::new(Encoding::Text)
    }

    fn list_sort(&mut self, of: &Sort<'m, 's>) -> Sort<'m, 's> {
        Rc::new(match of.solver(self.engine) {
            Ok(member) => Encoding::List {
                of: Rc::clone(of),
                sort: self.engine.seq_sort(member),
            },
            Err(why) => Encoding::Unmeant(why),
        })
    }

    fn set_sort(&mut self, of: &Sort<'m, 's>) -> Sort<'m, 's> {
        Rc::new(match of.solver(self.engine) {
            Ok(member) => Encoding::Set {
                of: Rc::clone(of),
                sort: self.engine.set_sort(member),
            },
            Err(why) => Encoding::Unmeant(why),
        })
    }

    fn map_sort(&mut self, key: &Sort<'m, 's>, held: &Sort<'m, 's>) -> Sort<'m, 's> {
        let sorts = key
            .solver(self.engine)
            .and_then(|k| Ok((k, held.solver(self.engine)?)));
        Rc::new(match sorts {
            Ok((k, h)) => Encoding::Map {
                key: Rc::clone(key),
                held: Rc::clone(held),
                sort: self.engine.map_sort(k, h),
            },
            Err(why) => Encoding::Unmeant(why),
        })
    }

    fn finite_sort(&mut self, of: Enumerated<'m>) -> Sort<'m, 's> {
        let sort = self.engine.finite_sort(of.count());
        Rc::new(Encoding::Finite { sort, of })
    }

    fn family(
        &mut self,
        of: DeclaredData<'m>,
        params: &[Sort<'m, 's>],
    ) -> Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>> {
        self.family_of(&of, params)
    }

    fn define(
        &mut self,
        of: &Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>>,
        parts: DataShape<'m, Sort<'m, 's>>,
    ) -> Result<(), Sort<'m, 's>> {
        let Ok(family) = of else {
            return Ok(());
        };
        family
            .declare(self.engine, &parts)
            .map_err(|why| Rc::new(Encoding::Unmeant(why)))
    }

    fn data_sort(
        &mut self,
        of: &Result<Rc<DataFamily<'m, 's>>, NoTerm<'m>>,
        args: &[Sort<'m, 's>],
    ) -> (Sort<'m, 's>, Unlaid<'s>) {
        match of.clone().and_then(|family| self.data_at(&family, args)) {
            Ok((made, sort)) => (made, Unlaid(Some(sort))),
            Err(why) => (Rc::new(Encoding::Unmeant(why)), Unlaid(None)),
        }
    }

    fn lay_out(&mut self, sort: Unlaid<'s>, parts: DataShape<'m, Sort<'m, 's>>) {
        if let Some(sort) = sort.0 {
            self.layouts.insert(sort, parts);
        }
    }

    fn opaque_sort(&mut self, of: OpaqueSort<'m>) -> Sort<'m, 's> {
        let sort = self.engine.opaque_sort();
        if of.is_of_none() {
            self.engine.set_apart(sort);
        } else if of.tells_none() {
            self.engine.keep_apart(sort);
        }
        Rc::new(Encoding::Opaque { sort, of })
    }

    fn tell_apart(&mut self, param: &Sort<'m, 's>, sort: Option<&Sort<'m, 's>>) {
        if let Encoding::Opaque { sort: param, .. } = **param {
            let sort = sort.and_then(|sort| sort.solver(self.engine).ok());
            self.engine.tell_apart(param, sort);
        }
    }

    fn failed_sort(&mut self, why: Unmeant<'m>) -> Sort<'m, 's> {
        Rc::new(Encoding::Unmeant(why.into()))
    }
}
