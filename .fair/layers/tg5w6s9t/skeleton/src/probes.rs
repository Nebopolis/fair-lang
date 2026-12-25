//! Concrete `.fair` expressions elaborated in a folder's scope: each written as a probe fn into a
//! copy of the design, which loads once for every expression.

use std::fmt::Write as _;

use fair_base::{DesignPath, FolderPath, Name, NodePath, Parts as _};
use fair_form::Format as _;
use fair_sema::model::declared::{Declared, kind};
use fair_terms::TermRef;

use crate::{Design, Modelled};

/// Expressions to elaborate in one folder under one set of `use` lines.
pub(crate) struct ProbeGroup<'a> {
    pub(crate) folder: &'a FolderPath,
    pub(crate) uses: &'a [String],
    pub(crate) exprs: Vec<Probe<'a>>,
}

/// One expression to elaborate.
#[derive(Clone, Copy)]
pub(crate) struct Probe<'a> {
    pub(crate) expr: &'a str,
    /// The type it is read against, as a call's argument is read against its parameter's; none
    /// to read it alone.
    pub(crate) ty: Option<&'a str>,
}

/// A copy of a design holding each expression of its groups as a probe fn, numbered across the
/// groups in order.
pub(crate) struct Probed {
    pub(crate) design: Design,
    /// Each expression's probe fn and whether it is read against a type, or why its text does
    /// not read.
    probes: Vec<Result<(NodePath, bool), String>>,
}

impl Design {
    /// A copy of this design with each expression of `groups` written as a probe fn, one file for
    /// each group: `fn fair_eval_probe_<n>(fair_eval_unit: bool) = ((<expr>) = (<expr>))`, or
    /// `fn fair_eval_probe_<n>(fair_eval_unit: bool) → <type> = (<expr>)` for one read against a
    /// type.
    pub(crate) fn probed(&self, groups: &[ProbeGroup<'_>]) -> Probed {
        todo!()
    }
}

impl Probed {
    /// The fn of probe `index` in `model`, a model of the copy.
    pub(crate) fn probe<'m>(
        &self,
        model: &'m Modelled,
        index: usize,
    ) -> Result<Declared<'m, kind::Fn>, String> {
        todo!()
    }

    /// `then` of probe `index`'s elaborated expression in `model`, a model of the copy: read
    /// against its type where it has one.
    pub(crate) fn with_expr<'m, R>(
        &self,
        model: &'m Modelled,
        index: usize,
        then: impl FnOnce(TermRef<'m>) -> R,
    ) -> Result<R, String> {
        todo!()
    }
}
