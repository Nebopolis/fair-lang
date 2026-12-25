//! The functions the library gives the checker: those the run gives the
//! value of, and the natives of those it computes.

use std::collections::BTreeSet;

use fair_base::FolderPath;
use fair_interp::library::{Delivered, Evaluating, Folders, NativeCall, Natives};
use fair_lang_derive::Role;
use fair_names::language::OwnEnum as _;
use fair_names::marks::{Role as _, Words};
use fair_names::standard::StdError;
use fair_sema::model::StdModel;
use fair_sema::model::declared::{Declared, Held, kind};
use fair_sema::model::roles::EnumCases;
use fair_sema::std_items::role::CoreNative;
use fair_value::{Bound, EvalValue, Evaluated, NoValue};

use crate::wire::WireCase;

/// The functions of std the natives compute besides the core's `reach` and
/// `spell_wire`, which std marks with their words: the library's, and those
/// of the `deliver` module.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(fn)]
pub(crate) enum NativeFn {
    /// The whole path of a file or a dir.
    PathOf,
    /// The members of a list, each after those its edges lead to.
    TopoOrder,
    /// Every folder of the design.
    Folders,
    /// The folders a folder's files import.
    Imports,
    /// The folder of the grouping deliverable whose scope holds a folder.
    GroupOf,
    /// The folder of the member whose scope holds a folder.
    MemberOf,
    /// The folders of the members a grouping deliverable names public.
    PublicOf,
}

impl NativeFn {
    /// Whether it computes its value from the design being evaluated.
    pub(crate) const fn reads_design(self) -> bool {
        todo!()
    }
}

/// The fields of the store the natives read.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(field)]
pub(crate) enum StoreRole {
    /// The path of a file of the store, read from the dir it lies under.
    FilePath,
    /// The dir a file of the store lies under.
    FileUnder,
    /// The path of a dir of the store, read from the dir it lies under.
    DirPath,
    /// The dir a dir of the store lies under.
    DirUnder,
}

/// The words of the library's own vocabularies, for the load's mark check.
#[must_use]
pub const fn words() -> &'static [Words] {
    todo!()
}

/// Std's natives: the library's functions, the core's `reach`, and the
/// `deliver` module's. They hold nothing: each call is handed its function.
#[derive(Debug)]
pub(crate) struct StdNatives;

/// The fields of std's store the natives read, each by its role, found once
/// when std is interpreted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StoreFields {
    /// `StoreRole::FilePath`.
    file_path: Held<kind::Field>,
    /// `StoreRole::FileUnder`.
    file_under: Held<kind::Field>,
    /// `StoreRole::DirPath`.
    dir_path: Held<kind::Field>,
    /// `StoreRole::DirUnder`.
    dir_under: Held<kind::Field>,
}

/// What the natives read of std, found once when std is interpreted.
#[derive(Debug)]
pub(crate) struct StdReads {
    store: StoreFields,
    /// The cases of std's `wire_case`.
    wire: EnumCases<WireCase>,
}

impl Natives for StdNatives {
    type Computes = NativeFn;
    type Reads = StdReads;

    fn reads_design(computes: NativeFn) -> bool {
        todo!()
    }

    fn reads(&self, std: &StdModel<NativeFn>) -> Result<StdReads, StdError> {
        todo!()
    }

    fn call(
        &self,
        computes: NativeFn,
        function: Declared<'_, kind::Fn>,
        reads: &StdReads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        todo!()
    }

    fn call_core(
        &self,
        native: CoreNative,
        reads: &StdReads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        todo!()
    }
}

/// The whole path of a file or a dir of the store: its own path read from
/// the whole path of the dir it lies under.
fn path_of(
    function: Declared<'_, kind::Fn>,
    reads: &StoreFields,
    call: &NativeCall<'_>,
    eval: &mut dyn Evaluating,
) -> Evaluated {
    todo!()
}

/// Every node a path of edges leads to from the nodes of the second
/// argument.
fn reach(call: &NativeCall<'_>, eval: &dyn Evaluating) -> Evaluated {
    todo!()
}

/// The members of a list, each after those its edges lead to.
fn topo_order(call: &NativeCall<'_>, eval: &dyn Evaluating) -> Evaluated {
    todo!()
}

/// A call of a native of the `deliver` module, with what the design being
/// evaluated holds of its folders and its deliverables.
struct DeliverCall<'c> {
    call: NativeCall<'c>,
    folders: Option<Folders<'c>>,
    delivered: Option<&'c dyn Delivered>,
}

impl<'c> DeliverCall<'c> {
    /// The call `call`, read in the evaluation `eval`.
    fn over(call: NativeCall<'c>, eval: &'c dyn Evaluating) -> Self {
        todo!()
    }

    /// The design's deliverables; faults when called in an interpretation with no bound deliverables.
    fn delivered(&self) -> Result<&dyn Delivered, NoValue> {
        todo!()
    }
}

impl DeliverCall<'_> {
    /// The design's folders; none where std alone is evaluated.
    fn folders(&self) -> Result<Folders<'_>, NoValue> {
        todo!()
    }

    /// The folder the argument at `nth` names; none for `none`.
    fn folder(&self, nth: usize) -> Result<Option<FolderPath>, NoValue> {
        todo!()
    }

    /// The folder the first argument names.
    fn of(&self) -> Result<FolderPath, NoValue> {
        todo!()
    }

    /// The set of the values that name `each`.
    fn set(&self, each: Vec<&FolderPath>) -> Evaluated {
        todo!()
    }

    /// The value that names `found`, or `none`.
    fn one(&self, found: Option<&FolderPath>) -> EvalValue {
        todo!()
    }
}

/// The ends of each edge of the set that is the first argument, read
/// through the fields the library fills the edge roles with.
fn edges(
    call: &NativeCall<'_>,
    eval: &dyn Evaluating,
) -> Result<Vec<(EvalValue, EvalValue)>, NoValue> {
    todo!()
}
