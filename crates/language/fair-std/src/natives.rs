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
    /// The whole path of a file or a dir where it has no unfilled holes, else none.
    FixedPath,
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
        match self {
            NativeFn::PathOf | NativeFn::FixedPath | NativeFn::TopoOrder => false,
            NativeFn::Folders
            | NativeFn::Imports
            | NativeFn::GroupOf
            | NativeFn::MemberOf
            | NativeFn::PublicOf => true,
        }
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
    &[NativeFn::WORDS, StoreRole::WORDS, WireCase::WORDS]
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
        computes.reads_design()
    }

    fn reads(&self, std: &StdModel<NativeFn>) -> Result<StdReads, StdError> {
        let roles = std.roles::<StoreRole>()?;
        let field = |role| roles.required_held(role);
        let store = StoreFields {
            file_path: field(StoreRole::FilePath),
            file_under: field(StoreRole::FileUnder),
            dir_path: field(StoreRole::DirPath),
            dir_under: field(StoreRole::DirUnder),
        };
        Ok(StdReads {
            store,
            wire: std.model().cases::<WireCase>()?,
        })
    }

    fn call(
        &self,
        computes: NativeFn,
        function: Declared<'_, kind::Fn>,
        reads: &StdReads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        match computes {
            NativeFn::PathOf => path_of(function, &reads.store, &call, eval),
            NativeFn::FixedPath => fixed_path(function, &reads.store, &call, eval),
            NativeFn::TopoOrder => topo_order(&call, eval),
            NativeFn::Folders => {
                let read = DeliverCall::over(call, eval);
                read.set(read.folders()?.all().iter().collect())
            }
            NativeFn::Imports => {
                let read = DeliverCall::over(call, eval);
                read.set(read.folders()?.imports(&read.of()?).iter().collect())
            }
            NativeFn::GroupOf => {
                let read = DeliverCall::over(call, eval);
                Ok(read.one(read.delivered()?.group_of(&read.of()?)))
            }
            NativeFn::MemberOf => {
                let read = DeliverCall::over(call, eval);
                Ok(read.one(read.delivered()?.member_of(&read.of()?)))
            }
            // No grouping deliverable names no member public.
            NativeFn::PublicOf => {
                let read = DeliverCall::over(call, eval);
                match read.folder(0)? {
                    Some(group) => read.set(read.delivered()?.public_of(&group)),
                    None => Ok(EvalValue::Set(BTreeSet::new())),
                }
            }
        }
    }

    fn call_core(
        &self,
        native: CoreNative,
        reads: &StdReads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        match native {
            CoreNative::Reach => reach(&call, eval),
            CoreNative::SpellWire => {
                let case = (reads.wire.case(call.get(0)?)).map_err(|_| call.outside())?;
                // `written: text` fixes the argument's form.
                let EvalValue::Text(written) = call.get(1)? else {
                    return Err(call.outside());
                };
                Ok(EvalValue::Text(Box::from(case.spell(written))))
            }
        }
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
    let (file_path, file_under) = (
        function.std(reads.file_path),
        function.std(reads.file_under),
    );
    let (dir_path, dir_under) = (function.std(reads.dir_path), function.std(reads.dir_under));
    let mut at = call.get(0)?.clone();
    let mut steps: Vec<String> = Vec::new();
    for _ in 0..Bound::DEPTH {
        if let Some(defined) = eval.follow(&at, call.at()) {
            at = defined?;
        }
        // A file has the file's fields, and a dir the dir's.
        let (path, under) = match file_path.read(&at) {
            Some(_) => (file_path, file_under),
            None => (dir_path, dir_under),
        };
        // A template with a hole has no value until the hole is filled.
        let Some(EvalValue::Text(own)) = path.read(&at) else {
            return Err(call.outside());
        };
        steps.push(own.to_string());
        // `under: NAME[dir]?` fixes `none`, which ends the walk, and a node.
        match under.read(&at) {
            Some(dir @ EvalValue::Node(_)) => at = dir.clone(),
            Some(EvalValue::None) => {
                let mut whole = EvalValue::Text(Box::from(""));
                for step in steps.iter().rev() {
                    let joined = [whole, EvalValue::Text(Box::from(step.as_str()))];
                    let [base, step] = &joined;
                    whole = base.join_path(step, call.at())?;
                }
                return Ok(whole);
            }
            _ => return Err(call.outside()),
        }
    }
    Err(NoValue::Past(Bound::Depth, call.at()))
}

/// The whole path of a file or a dir where its path and every enclosing dir's
/// path have no unfilled template holes; `none` where a hole leaves it open.
fn fixed_path(
    function: Declared<'_, kind::Fn>,
    reads: &StoreFields,
    call: &NativeCall<'_>,
    eval: &mut dyn Evaluating,
) -> Evaluated {
    match path_of(function, reads, call, eval) {
        Ok(whole) => Ok(whole),
        Err(NoValue::Holed(_) | NoValue::Outside(_)) => Ok(EvalValue::None),
        Err(why) => Err(why),
    }
}

/// Every node a path of edges leads to from the nodes of the second
/// argument.
fn reach(call: &NativeCall<'_>, eval: &dyn Evaluating) -> Evaluated {
    let edges = edges(call, eval)?;
    let mut reached: BTreeSet<EvalValue> = call.members(1)?.into_iter().cloned().collect();
    let mut open: Vec<EvalValue> = reached.iter().cloned().collect();
    while let Some(from) = open.pop() {
        for (a, b) in &edges {
            if *a == from && reached.insert(b.clone()) {
                open.push(b.clone());
            }
        }
    }
    Ok(EvalValue::Set(reached))
}

/// The members of a list, each after those its edges lead to.
fn topo_order(call: &NativeCall<'_>, eval: &dyn Evaluating) -> Evaluated {
    let edges = edges(call, eval)?;
    let once = call.get(1)?.dedupe(call.at())?;
    let mut left = once.members().ok_or_else(|| call.outside())?;
    let mut placed = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let waits = |x: &EvalValue, left: &[&EvalValue]| {
            edges.iter().any(|(a, b)| a == x && left.contains(&b))
        };
        let next = left.iter().position(|x| !waits(x, &left));
        let next = next.ok_or_else(|| call.outside())?;
        placed.push(left.remove(next).clone());
    }
    Ok(EvalValue::List(placed.into()))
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
        DeliverCall {
            call,
            folders: eval.folders(),
            delivered: eval.delivered(),
        }
    }

    /// The design's deliverables; faults when called in an interpretation with no bound deliverables.
    fn delivered(&self) -> Result<&dyn Delivered, NoValue> {
        self.delivered
            .ok_or(NoValue::Fault(fair_value::CheckerFault::UnboundEnv))
    }
}

impl DeliverCall<'_> {
    /// The design's folders; none where std alone is evaluated.
    fn folders(&self) -> Result<Folders<'_>, NoValue> {
        self.folders.ok_or_else(|| self.call.outside())
    }

    /// The folder the argument at `nth` names; none for `none`.
    fn folder(&self, nth: usize) -> Result<Option<FolderPath>, NoValue> {
        // `KIND[folder]?` fixes `none` and a node.
        let value = self.call.get(nth)?;
        match value {
            EvalValue::None => Ok(None),
            EvalValue::Node(_) => {
                (self.folders()?.folder(value).map(Some)).ok_or_else(|| self.call.outside())
            }
            _ => Err(self.call.outside()),
        }
    }

    /// The folder the first argument names.
    fn of(&self) -> Result<FolderPath, NoValue> {
        self.folder(0)?.ok_or_else(|| self.call.outside())
    }

    /// The set of the values that name `each`.
    fn set(&self, each: Vec<&FolderPath>) -> Evaluated {
        let folders = self.folders()?;
        let values = each.into_iter().filter_map(|one| folders.value(one));
        Ok(EvalValue::Set(values.collect()))
    }

    /// The value that names `found`, or `none`.
    fn one(&self, found: Option<&FolderPath>) -> EvalValue {
        let value = found.and_then(|one| self.folders.and_then(|folders| folders.value(one)));
        value.unwrap_or(EvalValue::None)
    }
}

/// The ends of each edge of the set that is the first argument, read
/// through the fields the library fills the edge roles with.
fn edges(
    call: &NativeCall<'_>,
    eval: &dyn Evaluating,
) -> Result<Vec<(EvalValue, EvalValue)>, NoValue> {
    let all: Vec<EvalValue> = call.members(0)?.into_iter().cloned().collect();
    let ends = eval.edges(&all).ok_or_else(|| call.outside())?;
    Ok(ends
        .into_iter()
        .map(|(from, to)| (from.clone(), to.clone()))
        .collect())
}
