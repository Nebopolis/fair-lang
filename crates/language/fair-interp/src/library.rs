//! The library as the core reads it. A library lays out std's modules, the
//! core types' and its own, which mark the declarations it fills the core's
//! roles with and the functions it gives the checker, and its natives
//! compute the ones it computes. Std is read over those modules. A native
//! reads the design being evaluated through [`Evaluating`]: its folders as
//! the core reads them, and the deliverables its interpretation was given.

use std::fmt;

use fair_base::FolderPath;
use fair_syntax::NodeRef;

use fair_names::layer::DeclaredFiles;
use fair_names::marks::Role;
use fair_names::standard::StdError;
use fair_sema::model::declared::{Declared, kind};

use fair_sema::model::StdModel;
use fair_sema::std_items::Claims;
use fair_sema::std_items::role::CoreNative;
use fair_value::{EvalValue, Evaluated, NoValue};

/// What the natives `N` claim of std's functions.
#[must_use]
pub const fn claims_of<N: Natives>() -> Claims<N::Computes> {
    Claims::of(N::reads_design)
}

/// The given functions std's own code computes, called at known arguments.
/// Natives hold nothing of the model: sema marks as theirs exactly the
/// functions the words of `Computes` claim, and hands each call its role.
/// They read the declarations of std they read in `Reads`, found once when
/// std is interpreted.
pub trait Natives: Send + Sync + fmt::Debug + 'static {
    /// The functions these natives compute, each by its word.
    type Computes: Role + Send + Sync;

    /// The declarations of std the natives read, each required role held
    /// typed as a [`Held`](fair_sema::model::declared::Held).
    type Reads: Send + Sync + fmt::Debug + 'static;

    /// Whether the function `computes` reads the design being evaluated,
    /// which a rule that calls it then reads too.
    fn reads_design(computes: Self::Computes) -> bool;

    /// Finds, once, the declarations of `std` the natives read.
    ///
    /// # Errors
    /// Std lacks a role the natives read.
    fn reads(&self, std: &StdModel<Self::Computes>) -> Result<Self::Reads, StdError>;

    /// The value of `call` of `function`, which is `computes`, reading
    /// std's declarations in `reads` and the evaluation through `eval`.
    ///
    /// # Errors
    /// The call has no value at these arguments.
    fn call(
        &self,
        computes: Self::Computes,
        function: Declared<'_, kind::Fn>,
        reads: &Self::Reads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated;

    /// The value of `call` of the core function `native`, reading std's
    /// declarations in `reads` and the evaluation through `eval`.
    ///
    /// # Errors
    /// The call has no value at these arguments.
    fn call_core(
        &self,
        native: CoreNative,
        reads: &Self::Reads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated;
}

/// One call of a native: its arguments and the node it is written at, with
/// the readers every native shares.
#[derive(Clone, Copy, Debug)]
pub struct NativeCall<'a> {
    args: &'a [EvalValue],
    at: NodeRef,
}

impl<'a> NativeCall<'a> {
    /// The call at `at` of `args`.
    pub(crate) const fn new(args: &'a [EvalValue], at: NodeRef) -> Self {
        NativeCall { args, at }
    }

    /// The node the call is written at.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        self.at
    }

    /// What a native answers where its arguments are not ones it computes
    /// at: no value outside the function's domain, at the call.
    #[must_use]
    pub const fn outside(&self) -> NoValue {
        NoValue::Outside(self.at)
    }

    /// The argument at `nth`.
    ///
    /// # Errors
    /// The call has no such argument.
    pub fn get(&self, nth: usize) -> Result<&'a EvalValue, NoValue> {
        self.args.get(nth).ok_or_else(|| self.outside())
    }

    /// The members of the list or set argument at `nth`.
    ///
    /// # Errors
    /// The argument is no list or set.
    pub fn members(&self, nth: usize) -> Result<Vec<&'a EvalValue>, NoValue> {
        self.get(nth)?.members().ok_or_else(|| self.outside())
    }
}

/// What a native reads of the evaluation that calls it.
pub trait Evaluating {
    /// The value `value` is defined as where it names a declaration, read at `at`; none where it names none.
    fn follow(&mut self, value: &EvalValue, at: NodeRef) -> Option<Evaluated>;

    /// The ends of each of `edges`, by the fields the library fills the edge roles with; none
    /// where it fills none or an edge has no such fields.
    fn edges<'v>(&self, edges: &'v [EvalValue]) -> Option<Vec<(&'v EvalValue, &'v EvalValue)>>;

    /// The folders of the design being evaluated, as the core reads them
    /// from its model; none where std alone is.
    fn folders(&self) -> Option<Folders<'_>>;

    /// The deliverables of the design being evaluated, which its
    /// interpretation was given; none where it was given none.
    fn delivered(&self) -> Option<&dyn Delivered>;
}

/// A design's folders as the core reads them from its model, which the
/// natives of an added module read: every folder, the folders the files of
/// each one import, and the value of `KIND[folder]` that names a folder,
/// and back.
#[derive(Clone, Copy)]
pub struct Folders<'m> {
    pub(crate) files: &'m DeclaredFiles,
}

/// What the given functions of the `deliver` module read of one design's
/// deliverables, beside its folders and imports, which the core reads
/// itself: the grouping deliverable and the member whose scopes hold a
/// folder, and the members a grouping deliverable names public, each by
/// its folder. A design's interpretation is given them once they resolve,
/// after it is modelled and before its rules are decided.
pub trait Delivered: Send + Sync + fmt::Debug {
    /// The folder of the grouping deliverable whose scope holds `folder`.
    fn group_of(&self, folder: &FolderPath) -> Option<&FolderPath>;

    /// The folder of the member whose scope holds `folder`.
    fn member_of(&self, folder: &FolderPath) -> Option<&FolderPath>;

    /// The folders of the members the grouping deliverable of `group` names public.
    fn public_of(&self, group: &FolderPath) -> Vec<&FolderPath>;
}
