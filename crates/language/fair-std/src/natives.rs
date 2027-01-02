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

/// The functions of std the natives compute besides the core's `reach`,
/// which std marks with their words: the library's, and those of the
/// `deliver` module.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(fn)]
pub(crate) enum NativeFn {
    /// The whole path of a file or a dir.
    PathOf,
    /// The whole path of a file or a dir where it has no unfilled holes, else none.
    FixedPath,
    /// Whether a path is another or lies below it.
    Under,
    /// Whether a path is relative with only plain steps.
    Plain,
    /// A path without its last step.
    Parent,
    /// The extension of a path's last step.
    Extension,
    /// The last step of a path.
    BaseName,
    /// The last step of a path without its extension.
    Stem,
    /// A path read from another.
    JoinPath,
    /// The spelling of a name in a wire case.
    SpellWire,
    /// The members of a list, each after those its edges lead to.
    TopoOrder,
    /// Whether one version string comes after another.
    VersionAfter,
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
            NativeFn::PathOf
            | NativeFn::FixedPath
            | NativeFn::Under
            | NativeFn::Plain
            | NativeFn::Parent
            | NativeFn::Extension
            | NativeFn::BaseName
            | NativeFn::Stem
            | NativeFn::JoinPath
            | NativeFn::SpellWire
            | NativeFn::TopoOrder
            | NativeFn::VersionAfter => false,
            NativeFn::GroupOf | NativeFn::MemberOf | NativeFn::PublicOf => true,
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

/// The `std.paths.path` record role, read by path and store natives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(record)]
pub(crate) enum PathRecordRole {
    /// `std.paths.path`.
    PathRecord,
}

/// The `std.paths.path.text` field role, read by path and store natives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(field)]
pub(crate) enum PathFieldRole {
    /// `std.paths.path.text`.
    PathField,
}

/// The words of the library's own vocabularies, for the load's mark check.
#[must_use]
pub const fn words() -> &'static [Words] {
    &[
        NativeFn::WORDS,
        StoreRole::WORDS,
        PathRecordRole::WORDS,
        PathFieldRole::WORDS,
        WireCase::WORDS,
    ]
}

/// Std's natives: the library's functions, the core's `reach`, and the
/// `deliver` module's. They hold nothing: each call is handed its function.
#[derive(Debug)]
pub(crate) struct StdNatives;

/// `std.paths.path` and its `text` field, found once when std is interpreted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PathFields {
    record: Held<kind::Record>,
    field: Held<kind::Field>,
}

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
    path: PathFields,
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
        let path_record = std.roles::<PathRecordRole>()?;
        let path_field = std.roles::<PathFieldRole>()?;
        let path = PathFields {
            record: path_record.required_held(PathRecordRole::PathRecord),
            field: path_field.required_held(PathFieldRole::PathField),
        };
        Ok(StdReads {
            store,
            path,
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
            NativeFn::PathOf => path_of(function, reads, &call, eval),
            NativeFn::FixedPath => fixed_path(function, reads, &call, eval),
            NativeFn::Under => path_under(function, &reads.path, &call),
            NativeFn::Plain => path_plain(function, &reads.path, &call),
            NativeFn::Parent => path_parent(function, &reads.path, &call),
            NativeFn::Extension => path_extension(function, &reads.path, &call),
            NativeFn::BaseName => path_base_name(function, &reads.path, &call),
            NativeFn::Stem => path_stem(function, &reads.path, &call),
            NativeFn::JoinPath => path_join(function, &reads.path, &call),
            NativeFn::SpellWire => {
                let case = (reads.wire.case(call.get(0)?)).map_err(|_| call.outside())?;
                // `written: text` fixes the argument's form.
                let EvalValue::Text(written) = call.get(1)? else {
                    return Err(call.outside());
                };
                Ok(EvalValue::Text(Box::from(case.spell(written))))
            }
            NativeFn::TopoOrder => topo_order(&call, eval),
            NativeFn::VersionAfter => version_after(&call),
            NativeFn::GroupOf => {
                let read = DeliverCall::over(call, eval);
                match read.folder(0)? {
                    Some(folder) => Ok(read.one(read.delivered()?.group_of(&folder))),
                    None => Ok(EvalValue::None),
                }
            }
            NativeFn::MemberOf => {
                let read = DeliverCall::over(call, eval);
                match read.folder(0)? {
                    Some(folder) => Ok(read.one(read.delivered()?.member_of(&folder))),
                    None => Ok(EvalValue::None),
                }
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
        _reads: &StdReads,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        match native {
            CoreNative::Reach => reach(&call, eval),
        }
    }
}

/// The last step of a path, as Rust's `Path::file_name` reads it: empty for `..`.
fn last_step(path: &str) -> &str {
    let last = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    if last == ".." { "" } else { last }
}

/// The stem and extension of a path's last step, as Rust's `file_stem`
/// and `extension` read them: a dot that starts the step parts nothing.
fn split_name(path: &str) -> (&str, &str) {
    let last = last_step(path);
    match last.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, extension),
        Some(_) | None => (last, ""),
    }
}

/// `q` read from `p`: `q` itself where it is absolute or `p` is empty.
fn join_path_str(p: &str, q: &str) -> String {
    if q.starts_with('/') || p.is_empty() {
        q.to_owned()
    } else {
        format!("{}/{q}", p.trim_end_matches('/'))
    }
}

/// Whether `p` is `q` or lies below it.
fn under_str(p: &str, q: &str) -> bool {
    if q.is_empty() {
        return p.is_empty();
    }
    let p_norm = p.trim_end_matches('/');
    let q_norm = q.trim_end_matches('/');
    if q_norm.is_empty() {
        p.starts_with('/')
    } else {
        p_norm
            .strip_prefix(q_norm)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }
}

fn read_path<'a>(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    value: &'a EvalValue,
    call: &NativeCall<'_>,
) -> Result<&'a str, NoValue> {
    let field = function.std(reads.field);
    let Some(EvalValue::Text(text)) = field.read(value) else {
        return Err(call.outside());
    };
    Ok(text)
}

fn make_path(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    text: impl Into<Box<str>>,
) -> Evaluated {
    let record = function.std(reads.record);
    let field = function.std(reads.field);
    record.construct([(field, EvalValue::Text(text.into()))])
}

fn path_under(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let (p, q) = (
        read_path(function, reads, call.get(0)?, call)?,
        read_path(function, reads, call.get(1)?, call)?,
    );
    Ok(EvalValue::Truth(under_str(p, q)))
}

fn path_plain(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let p = read_path(function, reads, call.get(0)?, call)?;
    let mut steps = p.split('/');
    Ok(EvalValue::Truth(
        steps.all(|step| !step.is_empty() && !step.starts_with('.')),
    ))
}

fn path_parent(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let p = read_path(function, reads, call.get(0)?, call)?;
    let parent = match p.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/",
        Some((parent, _)) => parent,
        None => "",
    };
    make_path(function, reads, parent)
}

fn path_extension(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let p = read_path(function, reads, call.get(0)?, call)?;
    Ok(EvalValue::Text(Box::from(split_name(p).1)))
}

fn path_base_name(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let p = read_path(function, reads, call.get(0)?, call)?;
    make_path(function, reads, last_step(p))
}

fn path_stem(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let p = read_path(function, reads, call.get(0)?, call)?;
    make_path(function, reads, split_name(p).0)
}

fn path_join(
    function: Declared<'_, kind::Fn>,
    reads: &PathFields,
    call: &NativeCall<'_>,
) -> Evaluated {
    let (p, q) = (
        read_path(function, reads, call.get(0)?, call)?,
        read_path(function, reads, call.get(1)?, call)?,
    );
    make_path(function, reads, join_path_str(p, q))
}

/// The whole path of a file or a dir of the store: its own path read from
/// the whole path of the dir it lies under.
fn path_of(
    function: Declared<'_, kind::Fn>,
    reads: &StdReads,
    call: &NativeCall<'_>,
    eval: &mut dyn Evaluating,
) -> Evaluated {
    let (file_path, file_under) = (
        function.std(reads.store.file_path),
        function.std(reads.store.file_under),
    );
    let (dir_path, dir_under) = (
        function.std(reads.store.dir_path),
        function.std(reads.store.dir_under),
    );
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
                let mut whole = String::new();
                for step in steps.iter().rev() {
                    whole = join_path_str(&whole, step);
                }
                return make_path(function, &reads.path, whole);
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
    reads: &StdReads,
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

    /// The folder the argument at `nth` names; none for `none` or an external folder.
    fn folder(&self, nth: usize) -> Result<Option<FolderPath>, NoValue> {
        // `KIND[folder]?` fixes `none` and a node.
        let value = self.call.get(nth)?;
        match value {
            EvalValue::None => Ok(None),
            EvalValue::Node(_) => Ok(self.folders()?.folder(value)),
            _ => Err(self.call.outside()),
        }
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

/// One run of a version. Numbers are ordered by their value and come before
/// every other run.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Run {
    /// A number: how many digits it has after its leading zeros, then them.
    Number(usize, Box<str>),
    /// Characters that are no digits.
    Other(Box<str>),
}

/// Splits a version string into runs of digits and other characters, without `.`.
fn version_runs(text: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    for part in text.split('.') {
        let each: Vec<char> = part.chars().collect();
        for run in each.chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit()) {
            let said: String = run.iter().collect();
            runs.push(if run.iter().all(char::is_ascii_digit) {
                let digits = said.trim_start_matches('0');
                Run::Number(digits.len(), digits.into())
            } else {
                Run::Other(said.into())
            });
        }
    }
    runs
}

/// Whether version string `a` comes after version string `b`.
fn version_after(call: &NativeCall<'_>) -> Evaluated {
    let (EvalValue::Text(a), EvalValue::Text(b)) = (call.get(0)?, call.get(1)?) else {
        return Err(call.outside());
    };
    Ok(EvalValue::Truth(version_runs(a) > version_runs(b)))
}

#[cfg(test)]
mod tests {
    use super::{under_str, version_runs};

    #[test]
    fn under_handles_empty_root_and_trailing_slashes() {
        assert!(!under_str("/foo", ""));
        assert!(under_str("", ""));
        assert!(under_str("/foo", "/"));
        assert!(under_str("/", "/"));
        assert!(!under_str("foo", "/"));
        assert!(under_str("a", "a/"));
        assert!(under_str("a/", "a"));
        assert!(under_str("a/b", "a/"));
        assert!(!under_str("ab", "a"));
    }

    #[test]
    fn versions_are_ordered_by_the_value_of_each_run_of_digits() {
        let ordered = [
            "1",
            "1.0",
            "1.0a",
            "1.2",
            "1.2b",
            "1.10",
            "1.010.1",
            "2.9b",
            "2.10",
            "v2",
            "v10",
            "v18446744073709551616",
        ];
        for (at, earlier) in ordered.iter().enumerate() {
            for (after, later) in ordered.iter().enumerate() {
                let says = version_runs(later) > version_runs(earlier);
                assert_eq!(says, after > at, "{later} after {earlier}");
            }
        }
        assert!(version_runs("1.02") <= version_runs("1.2"));
    }
}
