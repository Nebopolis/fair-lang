//! Narrowing: what a condition says of a place where it holds. Facts are kept
//! by resolved `Place<Building>` and step phase (`after`), and leaf condition
//! narrowings are read through [`fair_terms::BuiltRef::narrows`].

use fair_terms::{Building, Fact, Place};
use fair_types::kind::OpenTy;

use crate::elab::Elab;
use crate::expr::DraftTerm;

impl Elab<'_, '_> {
    /// `term` under each step that reads the same value as another type.
    pub(super) fn bare(&self, term: DraftTerm) -> DraftTerm {
        todo!()
    }

    /// `term` as its declaration types it: under each narrowing a test told of
    /// the place it reads.
    pub(super) fn declared(&self, term: DraftTerm) -> DraftTerm {
        todo!()
    }

    /// The unprimed place `term` reads, where it reads one.
    pub(super) fn place(&self, term: DraftTerm) -> Option<Place<Building>> {
        todo!()
    }

    /// The type `a` and `b` are both read as, where there is one.
    pub(super) fn joined(
        &mut self,
        a: OpenTy,
        b: OpenTy,
    ) -> Result<Option<OpenTy>, fair_lang_base::Reported> {
        todo!()
    }

    /// The fact that `term`, a place, is of `ty`.
    pub(super) fn fact(&self, term: DraftTerm, ty: OpenTy) -> Option<Fact<Building>> {
        todo!()
    }

    /// `term`, or `term` read as the type the nearest fact of its place says.
    pub(super) fn narrowed(&mut self, term: DraftTerm) -> DraftTerm {
        todo!()
    }

    /// What holds where `cond` governs (`holds` true or false).
    pub(super) fn learn(&mut self, cond: DraftTerm, holds: bool) -> Vec<Fact<Building>> {
        todo!()
    }
}
