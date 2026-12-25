//! The paths of declarations' own lines that rest on a type: what a
//! machine runs over and the states its lines name, what an effect reads
//! and writes, what a flow carries, and a member read through a value.
//! The declaring stage lists them, and each is resolved here once every
//! declaration's type is read: by the one resolver as far as names go,
//! and from there through the declared type of each value on the way. A
//! name of an expression is not among them: it stays for the stage that
//! types expressions.

use std::collections::BTreeMap;

use crate::codes::TypesCode;
use fair_base::Name;
use fair_lang_base::{FileId, Reported, error_code};
use fair_lang_derive::Group;
use fair_names::declare::{Linking, PathLookup, Refer, StateAt};
use fair_names::layout::asked::MemberKey;
use fair_names::layout::states::StateName;
use fair_names::path_at::PathAt;
use fair_names::scope::missing::Miss;
use fair_names::scope::occurs::Occurrence;
use fair_names::scope::{
    AnyPlace, Instance, InstanceLink, Link, Linkable, Linked, Named, Resolution, Unlinked, Wants,
};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    ComponentId, ConstId, EachId, EnumId, FieldId, Group, MachineId, ParamId, RecordId, Sym,
    SymView, TypeParamId, ValueId, VarId, VariantId,
};
use fair_syntax::{Node, NodeId, NodeRef, Slot};

use crate::asks::Records;
use crate::fit::Relation;
use crate::kind::{NoVar, NotForm, TyForm, TyId};
use crate::member::Joined;
use crate::read::{Reader, Signing};
use crate::ways::Unlisted;
use crate::{MachineLine, MachineSig, Signatures, StateSet};

/// What a machine's line may name as states: a state or a subset of them,
/// or a const that chooses one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
enum NamesStates {
    /// A state, or each state of a subset.
    State(StateName),
    /// The state a const chooses.
    Choice(ConstId),
}

/// What a member may be read of where a path reads one through a type:
/// a declaration that states the type of a value, or a machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
enum ReadThrough {
    /// A parameter.
    Param(ParamId),
    /// A const.
    Const(ConstId),
    /// A var.
    Var(VarId),
    /// A declared value.
    Value(ValueId),
    /// A field.
    Field(FieldId),
    /// The member a machine runs an instance for.
    Each(EachId),
    /// A machine, through its instance.
    Machine(MachineId),
}

/// A name of a path on a declaration's line: the symbol it names, and
/// the type of the value that is, where it is one. A member read through
/// a value has the type the read gives the field of every arm.
#[derive(Clone, Copy, Debug)]
struct PathStep {
    symbol: Sym,
    ty: Option<TyId>,
}

impl Reader<'_, Signing> {
    /// Resolves every path the declaring stage left for this one, and
    /// links each scope it left. The machines come first: a path of
    /// another line may read a machine's instance.
    pub(crate) fn place_all(
        &mut self,
        paths: Vec<Refer>,
        states: Vec<StateAt>,
        machines: BTreeMap<MachineId, Unlinked<InstanceLink>>,
        components: Vec<Linking<ComponentId>>,
        rules: Vec<Linking<MachineId>>,
    ) {
        todo!()
    }

    /// Links the scope of `linking` to what its path names, once every
    /// machine's instance is linked. A path that still rests on a type
    /// reads a member of a value, which is no declaration.
    fn link<G: SymView>(&mut self, linking: Linking<G>) -> Linked
    where
        Link<G>: Linkable,
    {
        todo!()
    }
}

// What a machine's line reads, which the stage that types expressions reads too.
impl<S> Reader<'_, S> {
    /// The instance of the type `instance` that some lines read, a
    /// machine's or that of the machines that do an effect: one whose
    /// fields it gives where it is a record, and else none.
    pub(crate) fn instance(&self, instance: Option<TyId>) -> Instance {
        todo!()
    }

    /// The record whose fields an instance of the type `ty` gives, where it is one.
    #[must_use]
    pub fn instance_record(&self, ty: TyId) -> Option<RecordId> {
        todo!()
    }
}

impl crate::SignedFiles {
    /// The states the resolved name at `node` names, of the enum
    /// `states`: a state, each state of a subset, or a const's choice.
    ///
    /// # Errors
    /// The name names none of them.
    pub fn state_set(&self, node: NodeRef, states: EnumId) -> Result<StateSet, Reported> {
        todo!()
    }
}

impl Reader<'_, Signing> {
    /// The type a member is read through where it is read of `of`: the
    /// type a value states, and the instance of a machine, where signing
    /// has read it.
    fn held(&self, of: Sym) -> Option<TyId> {
        todo!()
    }

    /// Resolves `refer` whole through names and then through declared types,
    /// storing what each name left for this stage is.
    fn place(&mut self, refer: &Refer) -> Option<Vec<PathStep>> {
        todo!()
    }

    /// Resolves a plain path left for this stage as far as the names and the
    /// declared types say, and stores what each name left for this stage is.
    fn place_plain(&mut self, file: FileId, path: &PathAt) -> Option<Vec<PathStep>> {
        todo!()
    }

    /// Walks each name of `path`, settling any member read through a value's
    /// declared type. Gives the step of each name where every name names a
    /// symbol.
    fn walk_placed(&mut self, file: FileId, path: &PathAt) -> Option<Vec<PathStep>> {
        todo!()
    }

    /// The member at `slot` of the value `of`, read through its type,
    /// and stored. A value whose type is not read stays for the stage
    /// that types expressions.
    fn through(
        &mut self,
        of: PathStep,
        file: FileId,
        (slot, name): (Slot, &Name),
    ) -> Option<PathStep> {
        todo!()
    }

    /// Whether a value of `ty` answers ops: an interface's, or one that
    /// reads a provision.
    fn answers(&self, ty: TyId) -> bool {
        todo!()
    }

    /// The member `name`, read at `at`, of a value of the type `ty`.
    fn value_member(&mut self, ty: TyId, name: &Name, at: NodeRef) -> Result<Joined<NoVar>, Miss> {
        todo!()
    }

    /// What the names read bare read of a machine's instance `instance`: a
    /// name read of one that holds no type, because `over` names an error,
    /// rests on that error.
    fn instance_reads(&self, instance: Option<TyId>, file: FileId, over: &PathAt) -> Instance {
        todo!()
    }

    /// Reads a machine's own line: the events it steps on, the member it
    /// runs an instance for, the instance, which it links `scope` to, and
    /// the enum of its states.
    fn machine(&mut self, machine: MachineId, scope: Unlinked<InstanceLink>) -> Linked {
        todo!()
    }

    /// What the resolved path `over` of a machine's line holds its state
    /// in, and the fields read of that.
    fn held_at(&self, file: FileId, over: &PathAt) -> (Option<StatePlace>, Box<[FieldId]>) {
        todo!()
    }

    /// The type of each member of a collection of the type `ty`.
    fn element(&mut self, ty: TyId, at: NodeRef) -> TyId {
        todo!()
    }

    /// The type of a member of what `path` names, which holds no value
    /// of a type read: the error a name of it rests on, where one names
    /// nothing, and else the error that says it is no collection.
    fn unheld(&mut self, file: FileId, path: &PathAt) -> TyId {
        todo!()
    }

    fn not_collection(&mut self, at: NodeRef) -> TyId {
        todo!()
    }

    /// The enum of the states of `machine`, whose state the path ending
    /// at `at` names as `over`, and the type the state is declared of.
    fn states(
        &self,
        machine: MachineId,
        over: Option<PathStep>,
        at: NodeRef,
    ) -> Result<(EnumId, TyId), Reported> {
        todo!()
    }

    /// Resolves a state a transition names: written alone it is a
    /// variant or a subset of the enum the machine runs over, whatever
    /// else has its name, and after a path it is what the path names.
    fn state(&mut self, state: StateAt) {
        todo!()
    }

    /// Resolves the name at `node`, left for this stage, as a state of
    /// the enum `states`, or the error the machine's line holds.
    fn settle_state(&mut self, node: NodeRef, states: &Result<EnumId, Reported>) {
        todo!()
    }
}
