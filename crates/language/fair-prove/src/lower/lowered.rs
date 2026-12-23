//! A value of the solver's domain: the solver's term, with the encoding of
//! the sort it is of, made together where the term is made.

use fair_solve::{Narrow, Term};

use super::{NoTerm, Sort};

/// A term of the solver and the sort of the domain it is a value of.
#[derive(Clone, Debug)]
pub(crate) struct Lowered<'m, 's> {
    term: Term<'s>,
    sort: Sort<'m, 's>,
}

impl<'m, 's> Lowered<'m, 's> {
    /// The term `term` as a value of `sort`.
    pub(crate) fn of(term: impl Into<Term<'s>>, sort: &Sort<'m, 's>) -> Lowered<'m, 's> {
        Lowered {
            term: term.into(),
            sort: std::rc::Rc::clone(sort),
        }
    }

    /// The solver's term.
    pub(crate) const fn term(&self) -> Term<'s> {
        self.term
    }

    /// The sort it is a value of.
    pub(crate) const fn sort(&self) -> &Sort<'m, 's> {
        &self.sort
    }

    /// The term as the handle `T` of the solver's sort an operation takes,
    /// or the checker's fault where it is of another.
    pub(crate) fn narrow<T: Narrow<'s>>(&self) -> Result<T, NoTerm<'m>> {
        Ok(self.term.narrow()?)
    }
}

/// Two values are one where their terms are: a term is of one sort.
impl PartialEq for Lowered<'_, '_> {
    fn eq(&self, other: &Self) -> bool {
        self.term == other.term
    }
}
