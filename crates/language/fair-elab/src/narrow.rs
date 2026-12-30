//! Narrowing: what a condition says of a place where it holds. Facts are kept
//! by resolved `Place<Building>` and step phase (`after`), and leaf condition
//! narrowings are read through [`fair_terms::BuiltRef::narrows`].

use fair_base::{Cited, CitedText};
use fair_terms::{Building, Fact, Place};
use fair_types::kind::OpenTy;

use crate::elab::Elab;
use crate::expr::DraftTerm;

impl Elab<'_, '_> {
    /// `term` under each step that reads the same value as another type.
    pub(super) fn bare(&self, term: DraftTerm) -> DraftTerm {
        self.draft.build.term_ref(term).bare()
    }

    /// `term` as its declaration types it: under each narrowing a test told of
    /// the place it reads.
    pub(super) fn declared(&self, term: DraftTerm) -> DraftTerm {
        self.draft.build.term_ref(term).declared()
    }

    /// The unprimed place `term` reads, where it reads one.
    pub(super) fn place(&self, term: DraftTerm) -> Option<Place<Building>> {
        self.draft.build.term_ref(term).place()
    }

    /// The type `a` and `b` are both read as, where there is one.
    pub(super) fn joined(
        &mut self,
        a: OpenTy,
        b: OpenTy,
    ) -> Result<Option<OpenTy>, fair_lang_base::Reported> {
        self.types.join(a, b).found()
    }

    /// `what`, which names what is given a value of `a` and one of `b`, and that
    /// no one type holds both.
    pub(super) fn not_joined(
        &mut self,
        what: CitedText<Cited>,
        (a, b): (OpenTy, OpenTy),
    ) -> CitedText<Cited> {
        what.text(" a ")
            .then(&self.types.said(a))
            .text(" and a ")
            .then(&self.types.said(b))
            .text(", which no one type holds")
    }

    /// The fact that `term`, a place, is of `ty`.
    pub(super) fn fact(&self, term: DraftTerm, ty: OpenTy) -> Option<Fact<Building>> {
        self.draft.build.term_ref(term).reads_fact(ty)
    }

    /// `term`, or `term` read as the type the nearest fact of its place says.
    pub(super) fn narrowed(&mut self, term: DraftTerm) -> DraftTerm {
        let Some(ty) = self
            .draft
            .build
            .term_ref(term)
            .narrowed_ty(&self.draft.facts)
        else {
            return term;
        };
        let at = self.node_of(term);
        self.lower_narrowed(term, ty, at)
    }

    /// What holds where `cond` governs (`holds` true or false).
    pub(super) fn learn(&mut self, cond: DraftTerm, holds: bool) -> Vec<Fact<Building>> {
        let mut said = vec![if holds {
            Fact::Holds(cond)
        } else {
            Fact::Fails(cond)
        }];
        let pairs = self
            .draft
            .build
            .term_ref(cond)
            .narrows(holds, &mut self.types);
        said.extend(
            pairs
                .into_iter()
                .filter_map(|(place, ty)| self.fact(place, ty)),
        );
        said
    }
}
