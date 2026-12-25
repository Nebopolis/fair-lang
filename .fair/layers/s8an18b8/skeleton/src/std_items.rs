//! The declarations of std the checker knows by what they are for. Each
//! carries `given <word>` in std's text, and a closed list of roles finds
//! the declarations that carry its words once, when std is declared. One
//! that is missing stops the load.

use std::collections::BTreeMap;

use fair_lang_base::{Diagnosed, Diags};
use fair_names::language::{Discharge, NodeKind, OwnEnum, ProcessEvent};
use fair_names::layer::DeclaredFiles;
use fair_names::marks::{Given, NameRole, Role, Words};
use fair_names::standard::StdError;
use fair_names::symbols::{EffectId, FieldId, FnId, Group as _, RecordId, VarId};
use fair_terms::Op;

use crate::form::AttrParts;
use crate::model::view::LineLayout;
use crate::term::{Viewed, Viewing};

pub mod role;

use fair_types::role::WORDS as TYPE_ROLE_WORDS;
use role::{CoreNative, HistoryFn, InterpRole, ModelFn, ModelRole};

/// What std's natives claim of std's functions, typed by their role vocabulary
/// `R`.
#[derive(Clone, Copy)]
pub struct Claims<R: Role> {
    reads_design: fn(R) -> bool,
}

impl<R: Role> Claims<R> {
    /// Claims for natives whose role vocabulary is `R`, with `reads_design`
    /// saying which roles read the design being evaluated.
    #[must_use]
    pub const fn of(reads_design: fn(R) -> bool) -> Claims<R> {
        todo!()
    }

    /// Whether `role` reads the design being evaluated.
    pub(crate) fn reads_design(self, role: R) -> bool {
        todo!()
    }
}

/// The words of the core's vocabularies, for the load's mark check: the
/// names, the three built-in enums, the types, the nodes' records, fields and
/// time unit, the computed functions, the functions that read the design and
/// its history, the model, the interpretation, and the functions std's natives
/// compute.
pub const CORE_WORDS: &[Words] = &[
    NameRole::WORDS,
    NodeKind::WORDS,
    Discharge::WORDS,
    ProcessEvent::WORDS,
    TYPE_ROLE_WORDS[0],
    TYPE_ROLE_WORDS[1],
    TYPE_ROLE_WORDS[2],
    TYPE_ROLE_WORDS[3],
    Op::WORDS,
    ModelFn::WORDS,
    HistoryFn::WORDS,
    ModelRole::WORDS,
    InterpRole::WORDS,
    CoreNative::WORDS,
    LineLayout::WORDS,
];

/// An attribute type's mark and the fields of its record.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct AttrRoles {
    pub(crate) record: RecordId,
    pub(crate) on: FieldId,
    pub(crate) repeatable: FieldId,
    pub(crate) conflicts: FieldId,
    pub(crate) reaches: FieldId,
}

/// The mark of an effect whose call steps a machine, with its fields.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct StepOfRoles {
    pub(crate) record: RecordId,
    pub(crate) machine: FieldId,
    pub(crate) on: FieldId,
}

/// The records a wire spells a member's name by.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub struct WireRoles {
    /// The spelling a format writes the members of a record or enum in.
    pub wire: RecordId,
    /// The case a wire spells names in.
    pub case: FieldId,
    /// The one spelling an outside format writes a member in.
    pub name: RecordId,
    /// That spelling.
    pub text: FieldId,
}

/// The marks of std.cli and std.http that say how a command and a route are
/// written, each with the fields the surface check reads.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct SurfaceRoles {
    pub(crate) program: Option<RecordId>,
    pub(crate) program_options: Option<FieldId>,
    pub(crate) positional: Option<RecordId>,
    pub(crate) group: Option<RecordId>,
    pub(crate) group_prefixed: Option<FieldId>,
    pub(crate) env: Option<RecordId>,
    pub(crate) env_name: Option<FieldId>,
    pub(crate) service: Option<RecordId>,
    pub(crate) headers: Option<RecordId>,
    pub(crate) headers_from: Option<FieldId>,
    pub(crate) route: Option<RecordId>,
    pub(crate) route_path: Option<FieldId>,
    pub(crate) route_method: Option<FieldId>,
    pub(crate) bodiless: Option<RecordId>,
    pub(crate) query: Option<RecordId>,
    pub(crate) header: Option<RecordId>,
    pub(crate) header_name: Option<FieldId>,
    pub(crate) body: Option<RecordId>,
    pub(crate) status: Option<RecordId>,
    pub(crate) status_code: Option<FieldId>,
}

/// The record of a view, the fields that state its layout, and the mark
/// that gives a variant the word its lines spell it as.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct ViewRoles {
    pub(crate) record: RecordId,
    pub(crate) of: FieldId,
    pub(crate) at: FieldId,
    pub(crate) shows: FieldId,
    pub(crate) layout: FieldId,
    pub(crate) word: Option<(RecordId, FieldId)>,
}

/// The declarations of std the checker reads by their roles, found once
/// when std is declared and shared by every design over it. Each role is
/// answered in one place.
#[derive(Clone, Debug, Diagnosed)]
pub struct Vocab {
    /// The moment of the step being taken, which every reader of a step's
    /// places has.
    pub(crate) now: VarId,
    /// The effect that sends a value along the flows from its component.
    pub(crate) send: EffectId,
    /// The mark of a record that is an attribute type, with its fields.
    pub(crate) attr: AttrRoles,
    /// The mark of an effect whose call steps a machine, with its fields.
    pub(crate) step_of: StepOfRoles,
    /// The mark of a flow that delivers the newest item of each key.
    pub(crate) latest: RecordId,
    /// The records a wire spells a member's name by.
    pub(crate) wire: WireRoles,
    /// The mark of a function whose body holds for every value of its
    /// parameters.
    pub(crate) law: RecordId,
    /// The mark of a field no two elements of a collection share.
    pub(crate) unique: RecordId,
    /// The mark of a rule or a law checked at each value up to a size.
    pub(crate) upto: RecordId,
    /// That size.
    pub(crate) upto_size: FieldId,
    /// The optional mark of a fact the world decides.
    pub(crate) observed: Option<RecordId>,
    /// The optional channel field of `observed`.
    pub(crate) observed_by: Option<FieldId>,
    /// The optional source field of `observed`.
    pub(crate) observed_of: Option<FieldId>,
    /// The optional mark of a component that is the outside.
    pub(crate) outside: Option<RecordId>,
    /// The optional version field of `outside`.
    pub(crate) outside_version: Option<FieldId>,
    /// The optional mark of a world fact (`std.observed.fact`).
    pub(crate) fact: Option<RecordId>,
    /// The optional mark of a component refining a higher-level component (`std.world.part_of`).
    pub(crate) component_refines: Option<RecordId>,
    /// The optional target component field of `std.world.part_of`.
    pub(crate) refines_of: Option<FieldId>,
    /// The optional mark of an event its own component's timer raises.
    pub(crate) timer: Option<RecordId>,
    /// The optional wait field of `timer`.
    pub(crate) timer_after: Option<FieldId>,
    /// The optional mark of a call that is given up after a time.
    pub(crate) limit: Option<RecordId>,
    /// The optional wait field of `limit`.
    pub(crate) limit_most: Option<FieldId>,
    /// The optional mark of a call whose program is not waited for.
    pub(crate) detached: Option<RecordId>,
    /// The optional mark of an effect whose call blocks the caller.
    pub(crate) blocking: Option<RecordId>,
    /// The optional source field of a graph edge.
    edge_from: Option<FieldId>,
    /// The optional target field of a graph edge.
    edge_to: Option<FieldId>,
    /// The marks of std.cli and std.http that say how a command and a route
    /// are written.
    pub(crate) surface: SurfaceRoles,
    /// The record of a view and the fields that state its layout.
    pub(crate) view: ViewRoles,
    /// The functions of std the checker computes, by their marks.
    pub(crate) ops: Given<Op>,
    /// The functions the checker gives and how.
    pub(crate) gives: Gives,
}

impl Vocab {
    /// Finds every role among the declarations of std, which `std` is the
    /// last layer of names of, with the functions std gives, and the
    /// functions the natives `claims` compute.
    ///
    /// # Errors
    /// std lacks a role, or has a variant with no case.
    pub(crate) fn find<R: Role>(std: &DeclaredFiles, claims: Claims<R>) -> Result<Vocab, StdError> {
        todo!()
    }

    /// The moment var of a step (`now`).
    #[must_use]
    pub const fn now(&self) -> VarId {
        todo!()
    }

    /// The records and fields a wire spells a member's name by.
    #[must_use]
    pub const fn wire(&self) -> WireRoles {
        todo!()
    }

    /// Whether `callee` is std's `send` effect.
    #[must_use]
    pub fn is_send(&self, callee: fair_terms::Callee) -> bool {
        todo!()
    }

    /// The std function marked with the computed operation `op`.
    #[must_use]
    pub fn op_fn(&self, op: Op) -> FnId {
        todo!()
    }

    /// The computed operation `function` is marked with, where it is one.
    #[must_use]
    pub fn fn_op(&self, function: FnId) -> Option<Op> {
        todo!()
    }

    /// The function the checker gives that `of` is, where it is one.
    #[must_use]
    pub fn given_fn(&self, of: FnId) -> Option<GivenFn> {
        todo!()
    }

    /// The core function std's natives compute that `of` is, where it is one.
    #[must_use]
    pub fn core_native(&self, of: FnId) -> Option<CoreNative> {
        todo!()
    }

    /// Whether `function` reads only the design's own nodes, which are the same in every state,
    /// so the design fixes its value at each argument.
    #[must_use]
    pub fn reads_model(&self, function: FnId) -> bool {
        todo!()
    }

    /// Whether the checker computes `function`: an [`Op`], or std's natives.
    #[must_use]
    pub fn computes(&self, function: FnId) -> bool {
        todo!()
    }

    /// Whether `function` reads the design being evaluated: a computed
    /// operation that reads the design's symbols, a model function, or a
    /// native that says so.
    #[must_use]
    pub fn reads_design(&self, function: FnId) -> bool {
        todo!()
    }

    /// The fields an edge of a graph leads from and to, where the library
    /// marks them.
    #[must_use]
    pub fn edge_fields(&self) -> Option<(FieldId, FieldId)> {
        todo!()
    }

    /// The `std.observed.fact` record, where the library marks it.
    #[must_use]
    pub const fn fact(&self) -> Option<RecordId> {
        todo!()
    }

    /// The `std.world.part_of` record and its `of` field, where the library marks them.
    #[must_use]
    pub const fn component_refines(&self) -> Option<(RecordId, FieldId)> {
        todo!()
    }

    /// The function `mark` marks a law, where it is a function's sound
    /// `via law`.
    #[must_use]
    pub(crate) fn law_of(&self, mark: Viewed<'_, AttrParts>) -> Option<FnId> {
        todo!()
    }
}

/// The functions std gives the checker, each by its mark.
#[derive(Clone, Debug)]
pub(crate) struct Gives {
    functions: BTreeMap<FnId, GivenFn>,
}

impl Diagnosed for Gives {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl Gives {
    /// What each function std marks is given as, read strictly through the
    /// typed role maps: a `ModelFn` reads the design, a `HistoryFn` its
    /// history, a `Run` function the run's value, and each core native and
    /// each function of `natives` are the natives', which read the design
    /// where `claims` says so.
    fn sorted<R: Role>(
        (model_fns, history_fns, model): (&Given<ModelFn>, &Given<HistoryFn>, &Given<ModelRole>),
        (core_natives, natives): (&Given<CoreNative>, &Given<R>),
        claims: Claims<R>,
    ) -> Gives {
        todo!()
    }

    /// The function the checker gives that `of` is, where it is one.
    #[must_use]
    pub(crate) fn function(&self, of: FnId) -> Option<GivenFn> {
        todo!()
    }

    /// The core function std's natives compute that `of` is, where it is one.
    #[must_use]
    pub(crate) fn core_native(&self, of: FnId) -> Option<CoreNative> {
        todo!()
    }

    /// Whether `function` reads the design being evaluated: the core's of
    /// the design's own nodes, or a native's that says so.
    #[must_use]
    pub(crate) fn reads_design(&self, function: FnId) -> bool {
        todo!()
    }
}

/// A function of std whose value the checker gives, by what it reads.
#[derive(Clone, Copy, Debug)]
pub enum GivenFn {
    /// A core function std's natives compute.
    CoreNative(CoreNative),
    /// A function std's natives claim and compute.
    Native {
        /// Whether it reads the design being evaluated.
        reads_design: bool,
    },
    /// One of the library whose value the run gives of its arguments.
    Arguments,
    /// One that reads the design's own nodes.
    Model(ModelFn),
    /// One that reads when an occasion last took place.
    History(HistoryFn),
}

impl GivenFn {
    /// Whether it reads the design being evaluated, decided for each case.
    pub(crate) const fn reads_design(self) -> bool {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use fair_terms::Op;

    use super::{CoreNative, GivenFn};

    #[test]
    fn ops_and_core_natives_answer_reads_design_per_function() {
        todo!()
    }
}
