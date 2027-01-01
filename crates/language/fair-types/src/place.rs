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
        for (machine, instance) in machines {
            self.machine(machine, instance);
        }
        for linking in components {
            self.link(linking);
        }
        for linking in rules {
            self.link(linking);
        }
        // A path read of what its line asks is the stage's that types
        // expressions, whole: that stage knows what is asked.
        for refer in paths {
            if !refer.how.typed() {
                self.place(&refer);
            }
        }
        for state in states {
            self.state(state);
        }
    }

    /// Links the scope of `linking` to what its path names, once every
    /// machine's instance is linked. A path that still rests on a type
    /// reads a member of a value, which is no declaration.
    fn link<G: SymView>(&mut self, linking: Linking<G>) -> Linked
    where
        Link<G>: Linkable,
    {
        let Linking { refer, scope } = linking;
        let settled = self.signed.names.settle_path(&refer);
        let wants = Wants::Kind(G::VALUE);
        let Refer { file, path, .. } = refer;
        let found: Result<G, Reported> = settled.symbol_or(|| self.of_value(&path, file, wants));
        self.signed
            .names
            .link(scope, found.map_or_else(Link::Failed, Link::Linked))
    }
}

// What a machine's line reads, which the stage that types expressions reads too.
impl<S> Reader<'_, S> {
    /// The instance of the type `instance` that some lines read, a
    /// machine's or that of the machines that do an effect: one whose
    /// fields it gives where it is a record, and else none.
    pub(crate) fn instance(&self, instance: Option<TyId>) -> Instance {
        let record = instance.and_then(|ty| self.instance_record(ty));
        record.map_or(Instance::Unheld, Instance::Record)
    }

    /// The record whose fields an instance of the type `ty` gives, where it is one.
    #[must_use]
    pub fn instance_record(&self, ty: TyId) -> Option<RecordId> {
        let types = &self.signed.typing.types;
        types.ty(ty).unrefined().as_record().map(|record| record.of)
    }
}

impl crate::SignedFiles {
    /// The states the resolved name at `node` names, of the enum
    /// `states`: a state, each state of a subset, or a const's choice.
    ///
    /// # Errors
    /// The name names none of them.
    pub fn state_set(&self, node: NodeRef, states: EnumId) -> Result<StateSet, Reported> {
        let symbols = self.names.symbols();
        let not_a_state = || {
            let what = "a machine's line names a state, a subset or a const of the state enum here";
            Reported::new(
                error_code!(TypesCode::Form),
                self.names.files().span(node),
                what.into(),
            )
        };
        let found = self.names.found_at(node).symbol_or(not_a_state)?;
        let choice = match NamesStates::of(found) {
            Some(NamesStates::State(state)) => {
                return state
                    .held(self.names.layouts(), symbols)
                    .map(StateSet::Are)
                    .map_err(|unlaid| unlaid.or_reported(not_a_state));
            }
            Some(NamesStates::Choice(choice)) => choice,
            None => return Err(not_a_state()),
        };
        let options = match self.typing.sigs.get(choice) {
            Some(ty) => match self.records().ways(&self.typing.types, *ty) {
                Ok(ways) => ways.enumerated().ok_or_else(not_a_state)?.1,
                Err(Unlisted::Broken(why)) => return Err(why),
                Err(Unlisted::Open) => return Err(not_a_state()),
            },
            None => symbols.variants(states).into(),
        };
        Ok(StateSet::Choice(choice, options))
    }
}

impl Reader<'_, Signing> {
    /// The type a member is read through where it is read of `of`: the
    /// type a value states, and the instance of a machine, where signing
    /// has read it.
    fn held(&self, of: Sym) -> Option<TyId> {
        match ReadThrough::of(of)? {
            ReadThrough::Param(id) => self.signed.typing.sigs.get(id).copied(),
            ReadThrough::Const(id) => self.signed.typing.sigs.get(id).copied(),
            ReadThrough::Var(id) => self.signed.typing.sigs.get(id).copied(),
            ReadThrough::Value(id) => self.signed.typing.sigs.get(id).map(|sig| sig.ty()),
            ReadThrough::Field(id) => self.signed.typing.sigs.get(id).copied(),
            ReadThrough::Each(id) => self.signed.typing.sigs.get(id).copied(),
            ReadThrough::Machine(id) => self.signed.typing.sigs.get(id)?.instance,
        }
    }

    /// Resolves `refer` whole through names and then through declared types,
    /// storing what each name left for this stage is.
    fn place(&mut self, refer: &Refer) -> Option<Vec<PathStep>> {
        drop(self.signed.names.settle_path(refer));
        self.walk_placed(refer.file, &refer.path)
    }

    /// Resolves a plain path left for this stage as far as the names and the
    /// declared types say, and stores what each name left for this stage is.
    fn place_plain(&mut self, file: FileId, path: &PathAt) -> Option<Vec<PathStep>> {
        let wants = AnyPlace::of(Wants::Any);
        (self.signed.names).settle_left(file, path.clone(), wants, PathLookup::Plain);
        self.walk_placed(file, path)
    }

    /// Walks each name of `path`, settling any member read through a value's
    /// declared type. Gives the step of each name where every name names a
    /// symbol.
    fn walk_placed(&mut self, file: FileId, path: &PathAt) -> Option<Vec<PathStep>> {
        let at = |slot: Slot| NodeId { file, slot };
        let mut steps: Vec<PathStep> = Vec::new();
        for (slot, name) in path.each() {
            let is = self.signed.names.occurrence(at(slot))?;
            let step = match (&is, steps.last()) {
                (Occurrence::Settled(named), _) => match named.found() {
                    Resolution::Is(symbol) => PathStep {
                        symbol,
                        ty: self.held(symbol),
                    },
                    Resolution::Missed(_) | Resolution::Later => return None,
                },
                (Occurrence::Later(_) | Occurrence::OfValue, Some(of)) => {
                    self.through(*of, file, (slot, name))?
                }
                (Occurrence::Later(_) | Occurrence::OfValue, None) => return None,
            };
            steps.push(step);
        }
        Some(steps)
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
        let read = match of.ty {
            Some(ty) => self.value_member(ty, name, NodeId { file, slot }),
            // A machine whose line is read and that runs over no instance.
            None if MachineId::of(of.symbol)
                .is_some_and(|machine| self.signed.typing.sigs.get(machine).is_some()) =>
            {
                Err(Miss::NoMember { of: of.symbol })
            }
            None => return None,
        };
        // A member no field names may be an op, which the stage that types the call reads.
        if read.is_err() && of.ty.is_some_and(|ty| self.answers(ty)) {
            return None;
        }
        let (is, step) = match read {
            Ok(joined) => {
                let symbol = joined.first.symbol();
                let ty = Some(joined.ty);
                (Named::Names(symbol), Some(PathStep { symbol, ty }))
            }
            Err(miss) => {
                let at = NodeRef { file, slot };
                let missed = self.signed.names.missed(at, name, miss);
                (Named::Missed(missed), None)
            }
        };
        self.settle_name(file, slot, is);
        step
    }

    /// Whether a value of `ty` answers ops: an interface's, or one that
    /// reads a provision.
    fn answers(&self, ty: TyId) -> bool {
        let bare = self.signed.typing.types.unrefined(ty);
        if self.signed.typing.types.kind(bare).is_met() {
            return true;
        }
        !Relation::new(&self.signed.typing.types, self.signed.records())
            .provisions_of(bare)
            .is_empty()
    }

    /// The member `name`, read at `at`, of a value of the type `ty`.
    fn value_member(&mut self, ty: TyId, name: &Name, at: NodeRef) -> Result<Joined<NoVar>, Miss> {
        let names = &self.signed.names;
        let sigs = Signatures::new(&self.signed.typing.sigs, names.symbols(), names.layouts());
        let records = Records::new(
            &self.signed.typing.shapes,
            self.signed.names.layouts(),
            sigs,
            &self.signed.typing.roles,
        );
        let types = &mut self.signed.typing.types;
        let read = records.member(types, ty, MemberKey::Name(name));
        let joined = read.and_then(|read| read.joined(|a, b| records.join(types, a, b).found()));
        joined.map_err(|unread| {
            let (types, symbols) = (&self.signed.typing.types, self.signed.names.symbols());
            let at = self.files.span(at);
            let written = MemberKey::Name(name).said(symbols);
            unread.miss_by_name(ty, &written, at, &mut |ty| types.said(ty, symbols))
        })
    }

    /// What the names read bare read of a machine's instance `instance`: a
    /// name read of one that holds no type, because `over` names an error,
    /// rests on that error.
    fn instance_reads(&self, instance: Option<TyId>, file: FileId, over: &PathAt) -> Instance {
        let unread = (instance.is_none())
            .then(|| self.signed.names.path_error(file, over).cloned())
            .flatten();
        unread.map_or_else(|| self.instance(instance), Instance::Failed)
    }

    /// Reads a machine's own line: the events it steps on, the member it
    /// runs an instance for, the instance, which it links `scope` to, and
    /// the enum of its states.
    fn machine(&mut self, machine: MachineId, scope: Unlinked<InstanceLink>) -> Linked {
        let symbols = self.signed.names.symbols();
        let decl = symbols.at(machine);
        let file = decl.file;
        // A name read of the instance of a line that did not read rests on its error.
        let files = self.files;
        let head = match files.node(decl).map(Node::head) {
            Some(Ok(head)) => head,
            Some(Err(failed)) => {
                let failed = Instance::Failed(failed.clone());
                return self.signed.names.link(scope, InstanceLink::from(failed));
            }
            None => {
                let why = self.unsigned(machine.symbol(), NodeRef::from(decl));
                let failed = Instance::Failed(why);
                return self.signed.names.link(scope, InstanceLink::from(failed));
            }
        };
        let each = symbols.under::<EachId>(machine).first().copied();
        let on = head.on().map(|on| self.machine_events(on, machine));
        if let (Some(of), Some(each)) = (head.each(), each) {
            let of = PathAt::of(of.of());
            let at = NodeId {
                file,
                slot: of.last(),
            };
            let over = self.place_plain(file, &of);
            let all = over.as_deref().and_then(<[PathStep]>::last);
            let member = match all.and_then(|all| all.ty) {
                Some(all) => self.element(all, at),
                None => self.unheld(file, &of),
            };
            self.signed.typing.sigs.state(each, member);
        }
        let head_over = PathAt::of(head.over());
        let at = head_over.last();
        let over = self.place_plain(file, &head_over);
        let named = over.as_deref().and_then(<[PathStep]>::last).copied();
        let states = self.states(machine, named, NodeId { file, slot: at });
        // Over a field of a var, the instance is what the var holds. Over
        // a field of a record, it is a value of the record.
        let read_of = match over.as_deref() {
            Some([.., of, _]) => Some(*of),
            Some(_) | None => None,
        };
        let instance = read_of.and_then(|of| {
            let record = RecordId::of(of.symbol);
            let whole = record.filter(|record| {
                self.signed
                    .names
                    .symbols()
                    .under::<TypeParamId>(*record)
                    .is_empty()
            });
            let whole = whole.map(|record| self.signed.typing.types.record(record, Vec::new()));
            of.ty.or(whole)
        });
        let reads = self.instance_reads(instance, file, &head_over);
        let linked = (self.signed.names).link(scope, InstanceLink::from(reads.clone()));
        let initial = head.initial().at();
        let ends: Vec<NodeRef> = head.terminal().map(Node::at).collect();
        let of = states.as_ref().map(|(of, _)| *of).map_err(Clone::clone);
        for node in std::iter::once(&initial).chain(&ends) {
            self.settle_state(*node, &of);
        }
        let line = states.map(|(states, ty)| {
            let terminal = ends.iter().map(|node| {
                let set = self.signed.state_set(*node, states)?;
                Ok(set.each().to_vec())
            });
            let terminal: Result<Vec<Vec<VariantId>>, Reported> = terminal.collect();
            let (root, fields) = self.held_at(file, &head_over);
            MachineLine {
                states,
                root,
                fields,
                ty,
                initial: self.signed.state_set(initial, states),
                terminal: terminal.map(|each| each.into_iter().flatten().collect()),
                otherwise: head.otherwise(),
            }
        });
        let each = head.each().and_then(|of| {
            let (root, fields) = self.held_at(file, &PathAt::of(of.of()));
            Some((root?, fields))
        });
        let sig = MachineSig {
            on,
            line,
            instance,
            each,
            reads,
        };
        self.signed.typing.sigs.state(machine, sig);
        linked
    }

    /// The event type after `on` on `machine`'s head, refusing a sum.
    fn machine_events(
        &mut self,
        on: fair_syntax::InStore<'_, fair_syntax::Path>,
        machine: MachineId,
    ) -> TyId {
        let path = PathAt::of(on);
        let at = on.last();
        let ty = self.read_path(&path, at, self.ctx(at, machine.symbol()));
        if self
            .signed
            .typing
            .types
            .form(ty, |form| matches!(form, TyForm::Sum(_)).then_some(()))
            .is_ok()
        {
            let what = "a machine takes the events of one enum, not a sum: write one enum \
                        with the variants of both";
            self.fail(error_code!(TypesCode::Form), at, what)
        } else {
            ty
        }
    }

    /// What the resolved path `over` of a machine's line holds its state
    /// in, and the fields read of that.
    fn held_at(&self, file: FileId, over: &PathAt) -> (Option<StatePlace>, Box<[FieldId]>) {
        let found = |slot| self.signed.names.symbol_at(NodeId { file, slot });
        let held = found(over.head().0).and_then(StatePlace::of);
        let members = over.slots().skip(1).filter_map(found);
        let fields = members.filter_map(FieldId::of);
        (held, fields.collect())
    }

    /// The type of each member of a collection of the type `ty`.
    fn element(&mut self, ty: TyId, at: NodeRef) -> TyId {
        match self.signed.typing.types.form(ty, |kind| match kind {
            TyForm::Listed(listed) => Some(listed.of),
            _ => None,
        }) {
            Ok(of) => of,
            Err(NotForm::Broken(_)) => self.signed.typing.types.unrefined(ty),
            Err(NotForm::Other(_)) => self.not_collection(at),
        }
    }

    /// The type of a member of what `path` names, which holds no value
    /// of a type read: the error a name of it rests on, where one names
    /// nothing, and else the error that says it is no collection.
    fn unheld(&mut self, file: FileId, path: &PathAt) -> TyId {
        if let Some(why) = self.signed.names.path_error(file, path) {
            return self.signed.typing.types.error(why.clone());
        }
        self.not_collection(NodeId {
            file,
            slot: path.last(),
        })
    }

    fn not_collection(&mut self, at: NodeRef) -> TyId {
        let what = "a machine runs an instance for each member of a list or a set";
        self.fail(error_code!(TypesCode::Form), at, what)
    }

    /// The enum of the states of `machine`, whose state the path ending
    /// at `at` names as `over`, and the type the state is declared of.
    fn states(
        &self,
        machine: MachineId,
        over: Option<PathStep>,
        at: NodeRef,
    ) -> Result<(EnumId, TyId), Reported> {
        let no_enum = || {
            let what = fair_base::CitedText::new()
                .text("the machine ")
                .cite(self.signed.names.symbols().path(machine.symbol()))
                .text(" runs over a state that is of no enum");
            Reported::new(
                error_code!(TypesCode::Form),
                self.files.span(at),
                what.into(),
            )
        };
        let Some(over) = over else {
            return Err(match self.signed.names.found_at(at).symbol_or(no_enum) {
                Err(why) => why,
                Ok(_) => no_enum(),
            });
        };
        let Some(ty) = over.ty else {
            return Err(no_enum());
        };
        match self.signed.typing.types.form(ty, |form| match form {
            TyForm::Enum(of) => Some(of.of),
            _ => None,
        }) {
            Ok(of) => Ok((of, ty)),
            Err(NotForm::Broken(why)) => Err(why),
            Err(NotForm::Other(_)) => Err(no_enum()),
        }
    }

    /// Resolves a state a transition names: written alone it is a
    /// variant or a subset of the enum the machine runs over, whatever
    /// else has its name, and after a path it is what the path names.
    fn state(&mut self, state: StateAt) {
        let StateAt {
            machine,
            file,
            path,
        } = state;
        let node = NodeId {
            file,
            slot: path.head().0,
        };
        if path.alone().is_none() {
            let wants = AnyPlace::of(Wants::Any);
            (self.signed.names).settle_left(file, path, wants, PathLookup::Plain);
            return;
        }
        // Where its own line did not read, that error is the one shown.
        let broken = || {
            self.signed
                .names
                .symbols()
                .broken(machine.symbol())
                .cloned()
                .map(Err)
        };
        let Some(states) = self
            .signed
            .typing
            .sigs
            .get(machine)
            .map(MachineSig::states)
            .or_else(broken)
        else {
            return;
        };
        self.settle_state(node, &states);
    }

    /// Resolves the name at `node`, left for this stage, as a state of
    /// the enum `states`, or the error the machine's line holds.
    fn settle_state(&mut self, node: NodeRef, states: &Result<EnumId, Reported>) {
        if !self.signed.names.is_left(node) {
            return;
        }
        let Some(name) = self.files.name_at(node).cloned() else {
            return;
        };
        let file = node.file;
        let head = node.slot;
        let miss = match states {
            Ok(of) => {
                // A const in scope is a state too, where it is of the enum.
                let named = || {
                    let found = self.signed.names.alone_at(node)?;
                    ConstId::of(found).is_some().then_some(found)
                };
                let found = self.signed.names.symbols().state(*of, &name).or_else(named);
                found.ok_or(Miss::NoMember { of: of.symbol() })
            }
            Err(why) => Err(Miss::Broken(why.clone())),
        };
        let is = match miss {
            Ok(found) => Named::Names(found),
            Err(miss) => {
                let at = NodeRef { file, slot: head };
                Named::Missed(self.signed.names.missed(at, &name, miss))
            }
        };
        self.settle_name(file, head, is);
    }
}
