//! Tree printer of core terms and patterns for elaboration and reading tests.

use std::fmt::Write;

use fair_base::{Cited, CitedText, Parts as _, Plainly};
use fair_lang_base::{Diags, Reported};
use fair_names::marks::Role as _;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{FieldId, Group as _, Symbols};
use fair_syntax::{Punct, Spelling};
use fair_types::fit::Coercion;
use fair_types::kind::Types;
use fair_types::num::NumKind;
use fair_types::{Signatures, SignedFiles};
use fair_value::Common;

use crate::called::{Callee, StepMade};
use crate::forms::{
    Atom, Binder, Cond, Constructed, Domain, FieldSource, Form, HoleLimit, MemberIn, Operation,
    Pat, PatNum, Place, PlaceRoot, Test, TypeArg, Undecided, Viewed, Written,
};
use crate::handles::{PatRef, TermRef, Terms};
use crate::ops::Binding;

impl Terms {
    /// Renders every root expression of this body as an indented term tree.
    #[must_use]
    pub fn shown(&self, signed: &SignedFiles) -> String {
        todo!()
    }
}

impl TermRef<'_> {
    /// Renders this term and its subterms as an indented term tree.
    #[must_use]
    pub fn shown(self, signed: &SignedFiles) -> String {
        todo!()
    }
}

struct TermPrinter<'a> {
    symbols: &'a Symbols,
    types: &'a Types,
    sigs: Signatures<'a>,
    out: String,
    depth: usize,
}

fn short_said(text: &CitedText<Cited>) -> String {
    todo!()
}

fn shown_error(why: &Reported) -> String {
    todo!()
}

fn callee_kind(callee: Callee) -> &'static str {
    todo!()
}

impl<'a> TermPrinter<'a> {
    fn new(signed: &'a SignedFiles) -> TermPrinter<'a> {
        todo!()
    }

    fn place(&self, place: StatePlace) -> String {
        todo!()
    }

    fn ty(&self, ty: fair_types::kind::TyId) -> String {
        todo!()
    }

    fn member(&self, path: &fair_value::MemberPath) -> String {
        todo!()
    }

    fn num(&self, kind: NumKind) -> String {
        todo!()
    }

    fn place_path(&self, place: &Place<Viewed<'_>>) -> String {
        todo!()
    }

    fn domain(&self, domain: &Domain<Viewed<'_>>, nth: &mut usize) -> String {
        todo!()
    }

    fn inits(&self, spreads: usize, fields: &[(FieldId, FieldSource<Viewed<'_>>)]) -> String {
        todo!()
    }

    fn common(&self, at: &Common) -> String {
        todo!()
    }

    fn cond(cond: Cond<Viewed<'_>>) -> String {
        todo!()
    }

    fn shown_types(&self, types: &[TypeArg<Viewed<'_>>]) -> String {
        todo!()
    }

    fn coercion(&self, how: &Coercion) -> String {
        todo!()
    }

    fn pat(&self, pat: PatRef<'_>) -> String {
        todo!()
    }

    fn term(&mut self, t: TermRef<'_>) {
        todo!()
    }

    fn head(&self, form: &Form<Viewed<'_>>) -> String {
        todo!()
    }

    fn written(&self, written: &Written<Viewed<'_>>) -> String {
        todo!()
    }

    fn written_lit(&self, written: &Written<Viewed<'_>>) -> String {
        todo!()
    }

    fn op(&self, op: &Operation<Viewed<'_>>) -> String {
        todo!()
    }

    fn binder(&self, binder: &Binder<Viewed<'_>>) -> String {
        todo!()
    }

    fn undecided(&self, undecided: &Undecided<Viewed<'_>>) -> String {
        todo!()
    }
}
