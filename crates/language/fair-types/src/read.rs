//! Reading a type where one is written. A type is an expression, and one
//! function reads an expression as a type: it gives the type's id, takes
//! a head the declaring stage resolved as that stage left it, and gives
//! each name that stage left for this one its answer, through the one
//! resolver, in the scope the name was left with. Each declaration's own
//! types are read once here and stored by its symbol.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use fair_base::{Cited, CitedText, Decimal, Name};
use fair_lang_base::{
    Diagnosed, ErrorCode, FileId, Id, Message, Rational, Reported, Span, error_code,
};
use fair_syntax::{
    AliasDecl, AnswerDecl, CollectionKind, ComponentDecl, ConstDecl, ConstHead, Each, EffectDecl,
    EnumDecl, Expr, FnDecl, InStore, InlineParts, InterfaceDecl, MachineDecl, MethodDecl, Node,
    NodeId, NodeRef, OpDecl, OpHead, Path, ProvidesDecl, ProvidesHead, RecordDecl, RuleDecl,
    SectionDecl, Slot, Stored, SubsetDecl, TypeFold, TypedName, UnitDecl, ValueDecl, VarDecl,
};

use crate::codes::TypesCode;
use fair_names::codes::NamesCode;
use fair_names::cycle::{Cycles, Graph, said};
use fair_names::declare::{PathLookup, ReachedScopes};
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::layout::Unlaid;
use fair_names::marks::NameRole;
use fair_names::path_at::PathAt;
use fair_names::scope::{
    AnyPlace, Asker, Instance, InstanceLink, Link, Named, Resolution, ScopeId, Wants,
};
use fair_names::symbols::declared::DeclAt;
use fair_names::symbols::forms::{FormLocal, TypeForm};
use fair_names::symbols::{
    AliasId, AnswerId, BindId, ComponentId, ConstId, EffectId, EnumId, FieldId, FieldOwner, FnId,
    FormNameId, Generic, Group, InterfaceId, MachineId, MethodId, OpId, OwnedSym, ParamId,
    Provider, ProvisionId, RangedId, RecordId, Routine, RuleId, SectionId, SubsetId, Sym,
    TypeParamId, TypedAt, UnitId, ValueId, VarId, VariantId, VariantOwner,
};
use fair_names::with_kinds;

use crate::asks::{Refine, RefineId, Scaled};
use crate::fit::Relation;
use crate::kind::{
    Base, Holes, Infer, Makes as _, NameTarget, OpenTypes, RefTy, TyForm, TyId, TypeOf, Types,
    kinds,
};
use crate::num::NumBase;
use crate::provide::heads::ProviderHead;
use crate::role::{CoreTypeRole, TypeRole};
use crate::taken::Substitutes as _;
use crate::{
    AnswerSig, Flow, FnSig, MethodSig, OpParam, OpPlace, OpSig, OpValue, ProvisionSig, SignTable,
    Signatures, SignedFiles, Unifier, ValueSig,
};

pub(crate) const OPEN_ROUNDS: usize = 64;

/// What kind of local a node binds.
#[derive(Clone, Copy, Debug)]
pub enum LocalKind {
    /// A binder's name before `∈`.
    Binder,
    /// A pattern's `@x`.
    Pattern,
    /// A local of the form the body stands in.
    Form(FormLocal),
}

/// What declaring a local made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum Declared {
    /// A binder's name.
    Binder(RangedId),
    /// A pattern's name.
    Pattern(BindId),
    /// A form's local and its name.
    Form(FormLocal, FormNameId),
}

impl Declared {
    /// The local's symbol, which every use of its name names.
    #[must_use]
    pub fn symbol(self) -> Sym {
        match self {
            Declared::Binder(id) => id.symbol(),
            Declared::Pattern(id) => id.symbol(),
            Declared::Form(_, id) => id.symbol(),
        }
    }

    /// The local of the form it is, where it is one.
    #[must_use]
    pub const fn form(self) -> Option<FormLocal> {
        match self {
            Declared::Form(which, _) => Some(which),
            Declared::Binder(_) | Declared::Pattern(_) => None,
        }
    }
}

/// What an expression looks like before its names are stored.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Looks {
    Type,
    /// `none`, which is a type beside a type and a value otherwise.
    Either,
    Value,
}

/// Where a type is written.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    /// The file it is written in.
    pub file: FileId,
    /// The scope its names read in.
    pub scope: ScopeId,
    /// The declaration whose line writes it.
    pub owner: Sym,
}

/// The stage that reads each declaration's own types. Only it reads a
/// signature that may not be stated yet.
pub(crate) enum Signing {}

/// The stage that types expressions, once signing has read every line.
/// It reads each signature signing settles, and solves the declared
/// values signing left.
pub enum Solving {}

/// The one reader of types, in the stage `S`. It reads every layer of
/// the names and types of the stages before its own, and writes only
/// into its own stage's layers: the answers to the names declaring left,
/// the types it reads, and the symbol of each local a body binds.
pub struct Reader<'a, S = Solving> {
    pub(super) signed: &'a mut SignedFiles,
    /// The files, as a copy the handles read while the names are written.
    pub(super) files: &'a Files,
    pub(super) stage: PhantomData<S>,
}

/// The units of one layer's own files, by the unit each counts in.
struct Counted<'a> {
    names: &'a DeclaredFiles,
    files: &'a Files,
}

impl Graph for Counted<'_> {
    type Node = UnitId;

    fn next(&self, node: UnitId) -> impl Iterator<Item = (UnitId, Span)> {
        let decl = self.names.symbols().at(node);
        let head = self.files.node(decl).and_then(|decl| decl.head().ok());
        let counted = head.and_then(InStore::quantity).and_then(|(_, unit)| {
            let at = unit.at();
            let found = self.names.symbol_at(at)?;
            Some((UnitId::of(found)?, self.files.span(at)))
        });
        counted.into_iter()
    }
}

impl Cycles for Counted<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[UnitId]) -> CitedText<Cited> {
        CitedText::new()
            .text("the units count in each other: ")
            .then(&said(cycle, self.names.symbols()))
    }
}

/// The reading of the type at `node` by the form it is written in.
struct AsWritten<'r, 'a, S> {
    reader: &'r mut Reader<'a, S>,
    node: NodeRef,
    ctx: Ctx,
}

impl<'a, S> TypeFold<'a> for AsWritten<'_, 'a, S> {
    type Out = TyId;

    fn type_path(&mut self, whole: Node<'a, Expr>) -> TyId {
        let path = whole.path().map(PathAt::steps);
        (self.reader).applied(path, &[], self.node, self.ctx)
    }

    fn type_applied(&mut self, head: Node<'a, Expr>, types: Each<'a, Expr>) -> TyId {
        let types: Vec<Node<'a, Expr>> = types.collect();
        let path = head.path().map(PathAt::steps);
        (self.reader).applied(path, &types, self.node, self.ctx)
    }

    fn type_none(&mut self) -> TyId {
        self.reader.signed.typing.types.none()
    }

    fn type_optional(&mut self, of: Node<'a, Expr>) -> TyId {
        let of = self.reader.read(of, self.ctx);
        self.reader.signed.typing.types.optional(of)
    }

    fn type_tuple(&mut self, items: Each<'a, Expr>) -> TyId {
        let elems: Vec<TyId> = items
            .into_iter()
            .map(|item| self.reader.read(item, self.ctx))
            .collect();
        self.reader.signed.typing.types.tuple(elems)
    }

    fn type_refined(&mut self, of: Node<'a, Expr>, pred: Node<'a, Expr>) -> TyId {
        let (reader, ctx) = (&mut *self.reader, self.ctx);
        let of = reader.read(of, ctx);
        let refine = reader
            .signed
            .typing
            .shapes
            .0
            .own_mut()
            .refines
            .alloc(Refine {
                of,
                pred: pred.at(),
                scope: ctx.scope,
                stated_by: ctx.owner,
                apart_by: Box::default(),
            });
        reader.signed.typing.types.refined(of, refine)
    }

    fn type_union(&mut self, left: Node<'a, Expr>, right: Node<'a, Expr>) -> TyId {
        let (reader, ctx) = (&mut *self.reader, self.ctx);
        let arms = [reader.read(left, ctx), reader.read(right, ctx)];
        reader.signed.typing.types.sum(arms)
    }

    fn type_meet(&mut self, left: Node<'a, Expr>, right: Node<'a, Expr>) -> TyId {
        let (reader, ctx) = (&mut *self.reader, self.ctx);
        let arms = [reader.read(left, ctx), reader.read(right, ctx)];
        reader.met(arms, self.node)
    }

    fn untyped(&mut self, whole: Node<'a, Expr>) -> TyId {
        let what = CitedText::new()
            .text("a type is meant here, and this is ")
            .text(&whole.form().to_string());
        (self.reader).fail(error_code!(TypesCode::Form), self.node, what)
    }
}

impl<S> Reader<'_, S> {
    /// Links both scopes a reached routine's names are read in: the
    /// instance's to `instance`, and the component's to `component`, which
    /// stays pending where no one component is.
    pub fn link_reached(
        &mut self,
        scopes: ReachedScopes,
        instance: Instance,
        component: Option<ComponentId>,
    ) {
        let names = &mut self.signed.names;
        names.link(scopes.instance, InstanceLink::from(instance));
        names.link(
            scopes.component,
            component.map_or(Link::Pending(()), Link::Linked),
        );
    }

    /// Settles the path `path` of `file`, left for this stage, as `found` where
    /// the stage found what it names, and otherwise leaves it to names to
    /// resolve it as any place takes it.
    pub fn settle_path(&mut self, file: FileId, path: PathAt, found: Option<Sym>) {
        if let Some(found) = found {
            self.settle_name(file, path.head().0, Named::Names(found));
        } else {
            let wants = AnyPlace::of(Wants::Any);
            (self.signed.names).settle_left(file, path, wants, PathLookup::Asked);
        }
    }

    /// Gives the name at `slot` of `file`, left for this stage, its answer.
    pub fn settle_name(&mut self, file: FileId, slot: Slot, is: Named) {
        self.signed.names.settle(NodeId { file, slot }, is);
    }

    /// Gives the name at `node`, left for this stage, the state of one
    /// that was not read: what it stands in is the error `why`, which is
    /// the one shown.
    pub fn rests_on(&mut self, node: NodeRef, why: Reported) {
        if self.files.name_at(node).is_some() {
            self.settle_name(node.file, node.slot, Named::Missed(why));
        }
    }

    /// Makes each name of the layer's own files that no stage resolved a
    /// fault of the checker that names it. The last stage calls it once
    /// every expression is read.
    pub fn fault_left(&mut self) {
        let left: Vec<NodeRef> = self.signed.names.unsettled().collect();
        for node in left {
            let written = self.files.name_at(node).map_or("", Name::as_str);
            let what = CitedText::new()
                .text("the checker read every expression and left `")
                .text(written)
                .text("` unresolved");
            let at = self.files.span(node);
            let why = Reported::new(error_code!(NamesCode::Left), at, what.into());
            self.signed.names.settle(node, Named::Fault(why));
        }
    }
}

impl<S> Reader<'_, S> {
    pub(crate) fn fail(&mut self, code: ErrorCode, at: NodeRef, what: impl Into<Message>) -> TyId {
        let why = Reported::new(code, self.files.span(at), what.into());
        self.signed.typing.types.error(why)
    }

    /// The relation over the open arena `open` and this stage's kept tables.
    #[must_use]
    pub fn relation<'r>(&'r self, open: &'r OpenTypes) -> Relation<'r, Infer> {
        Relation::new(open, self.signed.records())
    }

    /// The layer the reader reads, which every read of a table goes through.
    #[must_use]
    pub fn layer(&self) -> &SignedFiles {
        self.signed
    }
}

impl<'a> Reader<'a> {
    /// Opens a per-body [`Unifier`] over `open` and this reader.
    pub fn unifier<'u>(&'u mut self, open: &'u mut OpenTypes) -> Unifier<'u, 'a> {
        Unifier::new(self, open)
    }
}

impl<'a, S> Reader<'a, S> {
    fn no_unit(&self, symbol: Sym, at: Span) -> Reported {
        let what = CitedText::new()
            .cite(self.signed.names.symbols().path(symbol))
            .text(" is no unit");
        Reported::new(error_code!(TypesCode::Unit), at, what.into())
    }

    /// Where the type written at `ty` of the declaration `owner` is written.
    pub(crate) fn ctx(&self, ty: NodeRef, owner: Sym) -> Ctx {
        let file = ty.file;
        Ctx {
            file,
            scope: self
                .signed
                .names
                .reads_in(file, self.signed.names.type_scope(ty)),
            owner,
        }
    }

    /// The type the expression `expr` writes. Each expression is read once.
    pub(crate) fn read(&mut self, expr: Node<'a, Expr>, ctx: Ctx) -> TyId {
        let node = expr.at();
        if let Some(known) = self.signed.typing.sigs.written(node) {
            return known;
        }
        let ty = expr.as_type(&mut AsWritten {
            reader: self,
            node,
            ctx,
        });
        self.signed
            .typing
            .sigs
            .write(node, ty, self.files.span(node));
        ty
    }

    /// The type the path `path` names, recorded at `node`.
    pub(crate) fn read_path(&mut self, path: &PathAt, node: NodeRef, ctx: Ctx) -> TyId {
        if let Some(known) = self.signed.typing.sigs.written(node) {
            return known;
        }
        let ty = self.applied(Some(path.clone()), &[], node, ctx);
        self.signed
            .typing
            .sigs
            .write(node, ty, self.files.span(node));
        ty
    }

    /// The type the expression kept at `id` of the file of `ctx` writes.
    pub(crate) fn read_at(&mut self, id: Id<Expr>, ctx: Ctx) -> TyId {
        let files = self.files;
        if let Some(expr) = files.node(NodeId {
            file: ctx.file,
            slot: id,
        }) {
            self.read(expr, ctx)
        } else {
            let node = NodeId {
                file: ctx.file,
                slot: Slot::from(id),
            };
            let what = "no file holds this type";
            self.fail(error_code!(TypesCode::Form), node, what)
        }
    }

    /// The meet of `arms`, each an interface or a meet of them, less each
    /// interface another arm includes.
    fn met(&mut self, arms: [TyId; 2], node: NodeRef) -> TyId {
        let mut each = Vec::new();
        for arm in arms {
            match self.signed.typing.types.kind(arm) {
                TyForm::Met(_) => each.extend(self.signed.typing.types.arms(arm)),
                TyForm::Error(kinds::Error(_)) => return arm,
                _ => {
                    let what = CitedText::new()
                        .text("`∩` meets interfaces, and ")
                        .then(
                            &self
                                .signed
                                .typing
                                .types
                                .said(arm, self.signed.names.symbols()),
                        )
                        .text(" is no interface: a value is of one record or enum");
                    return self.fail(error_code!(TypesCode::Form), node, what);
                }
            }
        }
        // An arm another includes at the arm's own arguments adds nothing.
        let mut kept = Vec::with_capacity(each.len());
        for arm in &each {
            let to = self
                .signed
                .typing
                .types
                .kind(*arm)
                .as_interface()
                .map(|(to, _)| to);
            let included = each.iter().any(|other| {
                other != arm
                    && to
                        .and_then(|to| self.included_at(*other, to))
                        .is_some_and(|at| at == *arm)
            });
            if !included {
                kept.push(*arm);
            }
        }
        self.signed.typing.types.meet(kept)
    }

    /// The interface of `to` at the arguments the interface `of` includes
    /// it at, through each include on the way: none where `of` does not
    /// include it, or an include on the way is not yet read.
    fn included_at(&mut self, of: TyId, to: InterfaceId) -> Option<TyId> {
        let (holder, args) = self.signed.typing.types.kind(of).as_interface()?;
        let args = args.to_vec();
        let sigs = &self.signed.typing.sigs;
        let tables = (self.signed.names.layouts(), self.signed.names.symbols());
        (self.signed.typing.types).included(tables, |node| sigs.written(node), (holder, &args), to)
    }

    /// What the path names. A path the declaring stage resolved is taken
    /// as stored. One it left for this stage is resolved in the scope it
    /// was left with, and each of its names is given its answer.
    fn named(&mut self, path: &PathAt, ctx: Ctx, wants: Wants) -> Result<Sym, Reported> {
        let at = |slot: Slot| NodeId {
            file: ctx.file,
            slot,
        };
        let last = at(path.last());
        let read = self
            .signed
            .names
            .read_path(ctx.file, path, AnyPlace::of(wants));
        let found = read.symbol_or(|| self.of_value(path, ctx.file, Wants::Type))?;
        self.public(found, last, ctx.owner)?;
        Ok(found)
    }

    /// The error of a path written where `wants` says whose names from
    /// some member on are read of a value. Each of those names is that miss.
    pub(crate) fn of_value(&mut self, path: &PathAt, file: FileId, wants: Wants) -> Reported {
        let left = |slot: &Slot| {
            let node = NodeId { file, slot: *slot };
            self.signed.names.is_open(node)
        };
        let left: Vec<Slot> = path.slots().filter(left).collect();
        let first = left.first().copied().unwrap_or(path.head().0);
        let at = self.files.span(NodeId { file, slot: first });
        let what = CitedText::new()
            .text(wants.as_str())
            .text(" is meant here, and this is read of a value");
        let why = Reported::new(error_code!(TypesCode::Form), at, what.into());
        if self.files.file(file).is_some() {
            for slot in left {
                self.settle_name(file, slot, Named::Missed(why.clone()));
            }
        }
        why
    }

    /// The error of a declaration marked `pub` whose own line names
    /// `found`, a type of the design that is not marked `pub`.
    fn public(&self, found: Sym, at: NodeRef, owner: Sym) -> Result<(), Reported> {
        if !self.signed.names.symbols().exposes_hidden(owner, found) {
            return Ok(());
        }
        let symbols = self.signed.names.symbols();
        let cited = match FieldId::of(owner) {
            Some(field) => symbols.owner(field).into(),
            None => owner,
        };
        let what = CitedText::new()
            .cite(symbols.path(cited))
            .text(" is marked `pub`, and it names the ")
            .text(found.kind().text())
            .text(" ")
            .cite(symbols.path(found))
            .text(", which is not marked `pub`");
        let at = self.files.span(at);
        Err(Reported::new(
            error_code!(NamesCode::Private),
            at,
            what.into(),
        ))
    }

    /// A type that is a path, with the type arguments given it.
    fn applied(
        &mut self,
        path: Option<PathAt>,
        args: &[Node<'a, Expr>],
        node: NodeRef,
        ctx: Ctx,
    ) -> TyId {
        let Some(path) = path else {
            let what = "what takes type arguments is a type named by a path";
            return self.fail(error_code!(TypesCode::Form), node, what);
        };
        match self.named(&path, ctx, Wants::Type) {
            Ok(found) => self.of_symbol(found, args, node, ctx),
            Err(why) => {
                self.unasked(args, ctx);
                self.signed.typing.types.error(why)
            }
        }
    }

    /// Reads type arguments nothing asks for, so each name of them has its answer.
    fn unasked(&mut self, args: &[Node<'a, Expr>], ctx: Ctx) {
        for arg in args {
            self.read(*arg, ctx);
        }
    }

    /// The error of the type arguments `args` where `symbol` takes
    /// `takes` of them. Arguments nothing asks for are read all the same.
    fn count(
        &mut self,
        symbol: Sym,
        args: &[Node<'a, Expr>],
        takes: &[usize],
        (at, ctx): (NodeRef, Ctx),
    ) -> Option<TyId> {
        let given = args.len();
        if takes.contains(&given) {
            return None;
        }
        self.unasked(args, ctx);
        let takes: Vec<_> = takes.iter().map(ToString::to_string).collect();
        let what = CitedText::new()
            .cite(self.signed.names.symbols().path(symbol))
            .text(" takes ")
            .text(&takes.join(" or "))
            .text(" type arguments, and ")
            .text(&given.to_string())
            .text(" are given");
        Some(self.fail(error_code!(TypesCode::Arity), at, what))
    }

    /// The types given to `of`, one for each of its type parameters: those
    /// written, then the default of each parameter after them.
    fn args(
        &mut self,
        of: impl Into<Generic>,
        args: &[Node<'a, Expr>],
        at: NodeRef,
        ctx: Ctx,
    ) -> Result<Vec<TyId>, TyId> {
        let of = of.into();
        let takes = self.takes(of);
        if let Some(error) = self.count(of.into(), args, &takes, (at, ctx)) {
            return Err(error);
        }
        let given = args.iter().map(|arg| self.read(*arg, ctx)).collect();
        Ok(self.defaulted(of, given))
    }

    /// How many type arguments `of` may be written with: each count from
    /// the last parameter with no default to every parameter.
    pub(crate) fn takes(&self, of: impl Into<Generic>) -> Vec<usize> {
        let symbols = self.signed.names.symbols();
        let params = symbols.under::<TypeParamId>(of);
        let needed = (params.iter())
            .rposition(|param| symbols.at(*param).ty.is_none())
            .map_or(0, |last| last + 1);
        (needed..=params.len()).collect()
    }

    /// `given`, the types of the first type parameters of `of`, with the
    /// default of each parameter after them, which reads those before it.
    /// A parameter with no default left over takes nothing.
    pub(crate) fn defaulted(&mut self, of: impl Into<Generic>, mut given: Vec<TyId>) -> Vec<TyId> {
        let params = self
            .signed
            .names
            .symbols()
            .under::<TypeParamId>(of)
            .to_vec();
        for (place, param) in params.iter().enumerate().skip(given.len()) {
            let Some(default) = self.default_of(*param) else {
                break;
            };
            let filled = self
                .signed
                .typing
                .types
                .subst(default, &params[..place], &given);
            given.push(filled);
        }
        given
    }

    /// `made`, or where it is a list or a set of a record with a field `via unique`, those of
    /// it in which no two members share the value of such a field.
    fn apart(&mut self, made: TyId) -> TyId {
        let types = &self.signed.typing.types;
        let Some((kind, member)) = types.ty(made).collection() else {
            return made;
        };
        let Some(record) = member.unrefined().as_record().map(|record| record.of) else {
            return made;
        };
        let stated = self.signed.shapes().apart(record, kind);
        match stated.or_else(|| self.state_apart(record, kind)) {
            Some(refine) => self.signed.typing.types.refined(made, refine),
            None => made,
        }
    }

    /// States of every collection of `kind` of `record` that no two members share the value
    /// of a field `via unique`: nothing where the record has none.
    fn state_apart(&mut self, record: RecordId, kind: CollectionKind) -> Option<RefineId> {
        let names = &self.signed.names;
        let fields = names.layouts().fields_of(record)?.ok()?;
        let unique = fields.filter_map(|of| Some((of, self.signed.shapes().unique_at(of)?)));
        let unique: Vec<(FieldId, NodeRef)> = unique.collect();
        let &(first, pred) = unique.first()?;
        let scope = names.reads_in(pred.file, names.scopes().inside(record.symbol()));
        let params = names.symbols().under::<TypeParamId>(record);
        let types = &mut self.signed.typing.types;
        let own = params.iter().map(|param| types.param(*param)).collect();
        let member = types.record(record, own);
        let of = types.collection(kind, member);
        let shapes = self.signed.typing.shapes.0.own_mut();
        let refine = shapes.refines.alloc(Refine {
            of,
            pred,
            scope,
            stated_by: first.symbol(),
            apart_by: unique.into_iter().map(|(field, _)| field).collect(),
        });
        shapes.apart.insert((record, kind), refine);
        Some(refine)
    }

    /// The type the type parameter `param` stands for where nothing gives
    /// it one, over the parameters before it, where its line writes one.
    pub(crate) fn default_of(&mut self, param: TypeParamId) -> Option<TyId> {
        let (default, ctx) = self.default_written(param)?;
        let named = self.signed.names.layouts().alias(param.symbol());
        Some(match named.map_err(Clone::clone) {
            Ok(_) => self.read(default, ctx),
            Err(why) => self.signed.typing.types.error(why),
        })
    }

    /// What the line of the type parameter `param` writes for its
    /// default, with where it is read.
    fn default_written(&self, param: TypeParamId) -> Option<(Node<'a, Expr>, Ctx)> {
        let symbols = self.signed.names.symbols();
        let at = symbols.at(param);
        let default = self.files.node(NodeId {
            file: at.name.file,
            slot: at.ty?,
        })?;
        Some((
            default,
            self.ctx(default.at(), symbols.owner(param).symbol()),
        ))
    }

    fn of_symbol(&mut self, found: Sym, args: &[Node<'a, Expr>], node: NodeRef, ctx: Ctx) -> TyId {
        let symbols = self.signed.names.symbols();
        let kind = found.kind();
        if let Some(why) = symbols.broken(found) {
            let why = why.clone();
            self.unasked(args, ctx);
            return self.signed.typing.types.error(why);
        }
        let Some(form) = TypeForm::of(found) else {
            let what = CitedText::new()
                .cite(self.signed.names.symbols().path(found))
                .text(" is ")
                .text(kind.one())
                .text(", where a type is meant");
            return self.fail(error_code!(TypesCode::Form), node, what);
        };
        OfSymbol {
            reader: self,
            found,
            args,
            at: (node, ctx),
        }
        .read(form)
    }

    /// A record as a type: one std's core gives a meaning of its own, or
    /// the record with its type arguments.
    fn record(&mut self, of: RecordId, args: &[Node<'a, Expr>], node: NodeRef, ctx: Ctx) -> TyId {
        let role = (self.signed.typing.roles.types.role(of.symbol()))
            .map(CoreTypeRole::Type)
            .or_else(|| (self.signed.names.name_role(of.symbol())).map(CoreTypeRole::Name));
        let Some(kind) = role else {
            return match self.args(of, args, node, ctx) {
                Ok(args) => self.signed.typing.types.record(of, args),
                Err(error) => error,
            };
        };
        let mut takes = self.takes(of);
        if kind.bare() && !takes.contains(&0) {
            takes.insert(0, 0);
        }
        if let Some(error) = self.count(of.symbol(), args, &takes, (node, ctx)) {
            return error;
        }
        let mut reader = OfRole {
            reader: self,
            of,
            args,
            at: (node, ctx),
        };
        match kind {
            CoreTypeRole::Type(types) => reader.read(types),
            CoreTypeRole::Name(names) => reader.read_name(names),
        }
    }

    /// The records `NAME[…]` names, each a path joined by `∪`.
    fn named_records(&mut self, arg: Node<'a, Expr>, ctx: Ctx) -> Result<Vec<RecordId>, TyId> {
        let mut named = Vec::new();
        for arm in arg.union_arms() {
            let node = arm.at();
            let path = arm.path().map(PathAt::steps);
            let found = match path.map(|path| self.named(&path, ctx, Wants::Record)) {
                Some(Ok(found)) => found,
                Some(Err(why)) => return Err(self.signed.typing.types.error(why)),
                None => {
                    let what = "`NAME[…]` takes records, each named by a path";
                    return Err(self.fail(error_code!(TypesCode::Form), node, what));
                }
            };
            let record = match self.signed.names.layouts().named(found) {
                Ok(record) => RecordId::of(record),
                Err(why) => return Err(self.signed.typing.types.error(why)),
            };
            let Some(record) = record else {
                let what = CitedText::new()
                    .cite(self.signed.names.symbols().path(found))
                    .text(" names no record for `NAME[…]`");
                return Err(self.fail(error_code!(TypesCode::Form), node, what));
            };
            named.push(record);
        }
        Ok(named)
    }

    /// The error of an argument at `at` that does not name a member of `of`.
    fn member_by_name(&self, of: Sym, at: NodeRef) -> Reported {
        let what = CitedText::new()
            .text("a member of ")
            .cite(self.signed.names.symbols().path(of))
            .text(" is meant here, by its name");
        Reported::new(
            error_code!(TypesCode::Form),
            self.files.span(at),
            what.into(),
        )
    }

    /// The member `name` written at `arg` of `of`, stored as what the name names.
    fn member_of(&mut self, of: Sym, arg: Node<'a, Expr>, ctx: Ctx) -> Result<Sym, TyId> {
        let node = arg.at();
        let Some(written) = arg.name() else {
            let why = self.member_by_name(of, node);
            return Err(self.signed.typing.types.error(why));
        };
        let (slot, name) = (written.at().slot, written.name().clone());
        let at = NodeRef {
            file: ctx.file,
            slot,
        };
        let found = self.signed.names.member(of, &name, Asker::selector());
        let found = found.missed_as(|miss| self.signed.names.missed(at, &name, miss));
        if let Some(named) = found.clone().settled() {
            self.settle_name(ctx.file, slot, named);
        }
        found
            .symbol_or(|| self.member_by_name(of, node))
            .map_err(|why| self.signed.typing.types.error(why))
    }

    /// The kinds `KIND[…]` names, each a variant of std's kinds of node.
    fn kinds(
        &mut self,
        arg: Node<'a, Expr>,
        ctx: Ctx,
    ) -> Result<Box<[fair_names::language::NodeKind]>, TyId> {
        let of = self.signed.typing.roles.node_kinds.enumeration().symbol();
        let mut kinds = Vec::new();
        for arm in arg.union_arms() {
            let found = self.member_of(of, arm, ctx)?;
            let variant = VariantId::of(found);
            kinds.extend(
                variant.and_then(|variant| self.signed.typing.roles.node_kinds.case(variant)),
            );
        }
        kinds.sort_unstable();
        kinds.dedup();
        Ok(kinds.into())
    }

    /// The field `member[…]` names: one of the record that writes the type.
    fn member(&mut self, arg: Node<'a, Expr>, ctx: Ctx) -> Result<FieldId, TyId> {
        let holder = match FieldId::of(ctx.owner) {
            Some(field) => self.signed.names.symbols().owner(field).into(),
            None => ctx.owner,
        };
        let found = self.member_of(holder, arg, ctx)?;
        FieldId::of(found).ok_or_else(|| {
            let node = arg.at();
            let what = CitedText::new()
                .cite(self.signed.names.symbols().path(found))
                .text(" is no field for `member[…]`");
            self.fail(error_code!(TypesCode::Form), node, what)
        })
    }

    /// The type whose fields are the holes of `template[…]`: a record, a
    /// list or a set of one, or a type parameter that stands for one.
    fn holes(&mut self, arg: Node<'a, Expr>, ctx: Ctx) -> Result<TyId, TyId> {
        let holes = self.read(arg, ctx);
        let ty = self.signed.typing.types.ty(holes);
        if ty.holes_record().is_some() || ty.as_param().is_some() || ty.rests_on().is_some() {
            return Ok(holes);
        }
        let node = arg.at();
        let said = self
            .signed
            .typing
            .types
            .said(holes, self.signed.names.symbols());
        let what = CitedText::new()
            .text("a template's holes are the fields of a record, not a ")
            .then(&said);
        Err(self.fail(error_code!(TypesCode::Form), node, what))
    }

    /// The fault of the declaration `of`, declared at `at`, read before
    /// signing stated it.
    pub(super) fn unsigned(&self, of: Sym, at: NodeRef) -> Reported {
        let what = CitedText::new()
            .text("the checker read ")
            .cite(self.signed.names.symbols().path(of))
            .text(" before it was signed");
        Reported::new(
            error_code!(NamesCode::Internal),
            self.files.span(at),
            what.into(),
        )
    }

    /// The type the alias `alias` stands for, over its own type
    /// parameters, as signing stated it.
    fn alias(&mut self, alias: AliasId) -> TyId {
        if let Some(known) = self.signed.typing.sigs.get(alias) {
            return *known;
        }
        let at = NodeRef::from(self.signed.names.symbols().at(alias));
        let why = self.unsigned(alias.symbol(), at);
        self.signed.typing.types.error(why)
    }

    /// States the type each alias of the layer's own files stands for,
    /// each after the aliases its type names. One on a cycle is the
    /// cycle's error, and its type is not read.
    fn sign_aliases(&mut self) {
        let symbols = self.signed.names.symbols();
        let own = (symbols.ids()).filter_map(AliasId::of).collect();
        for alias in self.signed.names.layouts().alias_order(symbols, own) {
            if self.signed.typing.sigs.get(alias).is_some() {
                continue;
            }
            let decl = self.signed.names.symbols().at(alias);
            let node = NodeRef::from(decl);
            let laid = self
                .signed
                .names
                .layouts()
                .alias(alias.symbol())
                .map_err(Clone::clone);
            let files = self.files;
            let head = files.node(decl).map(Node::head);
            let ty = match (laid, head) {
                (Err(why), _) => self.signed.typing.types.error(why),
                (Ok(_), Some(Ok(head))) => match head.of() {
                    Some(of) => {
                        let ty = of.ty();
                        let ctx = self.ctx(ty.at(), alias.symbol());
                        self.read(ty, ctx)
                    }
                    None => self.signed.typing.types.opaque(alias),
                },
                (Ok(_), Some(Err(failed))) => self.signed.typing.types.error(failed.clone()),
                (Ok(_), None) => {
                    let why = self.unsigned(alias.symbol(), node);
                    self.signed.typing.types.error(why)
                }
            };
            self.signed.typing.sigs.state(alias, ty);
        }
    }

    /// The unit `unit` by the unit it counts in, as signing stated it.
    fn unit(&self, unit: UnitId) -> Result<Scaled, Reported> {
        if let Some(known) = self.signed.typing.shapes.unit(unit) {
            return known.clone();
        }
        let at = NodeRef::from(self.signed.names.symbols().at(unit));
        Err(self.unsigned(unit.symbol(), at))
    }

    /// States each unit of the layer's own files by the unit it counts
    /// in, each after the unit it counts in. One on a cycle is the
    /// cycle's error.
    fn sign_units(&mut self) {
        let own: Vec<UnitId> = self
            .signed
            .names
            .symbols()
            .ids()
            .filter_map(UnitId::of)
            .collect();
        let graph = Counted {
            names: &self.signed.names,
            files: self.files,
        };
        let cycles = graph.cycles(own.iter().copied());
        let order = graph.after_named(own.iter().copied());
        for (cycle, why) in cycles {
            for unit in cycle {
                self.signed
                    .typing
                    .shapes
                    .0
                    .own_mut()
                    .units
                    .insert(unit, Err(why.clone()));
            }
        }
        for unit in order {
            if self.signed.typing.shapes.unit(unit).is_some() {
                continue;
            }
            let decl = self.signed.names.symbols().at(unit);
            let head = self.files.node(decl).and_then(|decl| decl.head().ok());
            let of = head.and_then(InStore::quantity);
            let of = of.map(|(count, unit)| (count, unit.at()));
            let scaled = match of {
                None => Ok(Scaled {
                    root: unit,
                    scale: Rational::from(1),
                }),
                Some(of) => self.scaled(NodeRef::from(decl), of),
            };
            self.signed
                .typing
                .shapes
                .0
                .own_mut()
                .units
                .insert(unit, scaled);
        }
    }

    /// A unit written at `node` as the quantity `of` of another unit,
    /// which the declaring stage looked up among units.
    fn scaled(
        &mut self,
        node: NodeRef,
        (value, base): (Decimal, NodeRef),
    ) -> Result<Scaled, Reported> {
        let span = self.files.span(node);
        let fault = || {
            let fault = "the checker reads a unit of a name it gave no state";
            Reported::new(error_code!(NamesCode::Internal), span, fault.into())
        };
        let found = self.signed.names.found_at(base).symbol_or(fault)?;
        let Some(unit) = UnitId::of(found) else {
            return Err(self.no_unit(found, span));
        };
        let counted = self.unit(unit)?;
        let count = Rational::try_from(value)
            .ok()
            .filter(|count| *count > Rational::from(0));
        let scale = count.and_then(|count| count.checked_mul(counted.scale).ok());
        let root = counted.root;
        scale.map(|scale| Scaled { root, scale }).ok_or_else(|| {
            let what = CitedText::new()
                .text("a unit counts a number above 0 of ")
                .cite(self.signed.names.symbols().path(found))
                .text(" that the checker computes with");
            Reported::new(error_code!(TypesCode::Unit), span, what.into())
        })
    }

    /// The type of a number of the unit `unit`: a span of time, where
    /// the unit counts in the one a span of time counts in, and else a
    /// quantity of the unit it counts in.
    ///
    /// # Errors
    /// `unit` is defined by itself or by what is none.
    pub(crate) fn measured(&mut self, unit: UnitId) -> Result<TyId, Reported> {
        let root = self.unit(unit)?.root;
        Ok(if root == self.signed.typing.roles.ms {
            self.signed.typing.types.base(Base::Num(NumBase::Duration))
        } else {
            self.signed.typing.types.quantity(root)
        })
    }

    /// The type that stands at `id`, read in `ctx`, where what stands
    /// there is a type and no value. A name a scope of the expression
    /// binds is the caller's to rule out first.
    pub(crate) fn as_type(&mut self, expr: Node<'a, Expr>, ctx: Ctx) -> Option<TyId> {
        match self.looks_of(expr, ctx) {
            Looks::Type => Some(self.read(expr, ctx)),
            Looks::Either | Looks::Value => None,
        }
    }

    /// Whether `expr` looks syntactically like a type in `ctx`.
    pub(crate) fn looks_type(&self, expr: Node<'_, Expr>, ctx: Ctx) -> bool {
        self.looks_of(expr, ctx) == Looks::Type
    }

    /// If `expr` is written as a union `left ∪ right`, returns its two sides.
    pub(crate) fn union_parts(expr: Node<'_, Expr>) -> Option<(Node<'_, Expr>, Node<'_, Expr>)> {
        struct UnionParts;
        impl<'p> TypeFold<'p> for UnionParts {
            type Out = Option<(Node<'p, Expr>, Node<'p, Expr>)>;
            fn type_path(&mut self, _: Node<'p, Expr>) -> Self::Out {
                None
            }
            fn type_none(&mut self) -> Self::Out {
                None
            }
            fn type_applied(&mut self, _: Node<'p, Expr>, _: Each<'p, Expr>) -> Self::Out {
                None
            }
            fn type_optional(&mut self, _: Node<'p, Expr>) -> Self::Out {
                None
            }
            fn type_tuple(&mut self, _: Each<'p, Expr>) -> Self::Out {
                None
            }
            fn type_refined(&mut self, _: Node<'p, Expr>, _: Node<'p, Expr>) -> Self::Out {
                None
            }
            fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Self::Out {
                Some((left, right))
            }
            fn type_meet(&mut self, _: Node<'p, Expr>, _: Node<'p, Expr>) -> Self::Out {
                None
            }
            fn untyped(&mut self, _: Node<'p, Expr>) -> Self::Out {
                None
            }
        }
        expr.as_type(&mut UnionParts)
    }

    /// The record a bare path written as a set of values names, where it
    /// takes type arguments the path does not give, so the set holds its
    /// values of every argument; the path's names are settled as a type's.
    pub(crate) fn bare_generic(&mut self, expr: Node<'a, Expr>, ctx: Ctx) -> Option<RecordId> {
        let steps = expr.path()?;
        let names: Vec<&Name> = steps.clone().map(|(_, name)| name).collect();
        let (head, rest) = names.split_first()?;
        let Resolution::Is(found) = self
            .signed
            .names
            .resolve(ctx.scope, head, rest, Wants::Type)
        else {
            return None;
        };
        let record = RecordId::of(found)?;
        let core = self.signed.typing.roles.types.role(found).is_some()
            || self.signed.names.name_role(found).is_some();
        if core || self.takes(record).contains(&0) {
            return None;
        }
        self.named(&PathAt::steps(steps), ctx, Wants::Type).ok()?;
        Some(record)
    }

    fn looks_of(&self, expr: Node<'_, Expr>, ctx: Ctx) -> Looks {
        expr.as_type(&mut Looking { reader: self, ctx })
    }

    /// What two arms of a type look like together.
    fn looks_both(&self, left: Node<'_, Expr>, right: Node<'_, Expr>, ctx: Ctx) -> Looks {
        match (self.looks_of(left, ctx), self.looks_of(right, ctx)) {
            (Looks::Value, _) | (_, Looks::Value) => Looks::Value,
            (Looks::Either, Looks::Either) => Looks::Either,
            (Looks::Type, _) | (_, Looks::Type) => Looks::Type,
        }
    }
}

/// What the type `whole` looks like before its names are stored, by the
/// form it is written in.
struct Looking<'r, 'a, S> {
    reader: &'r Reader<'a, S>,
    ctx: Ctx,
}

impl<'p, S> TypeFold<'p> for Looking<'_, '_, S> {
    type Out = Looks;

    fn type_path(&mut self, whole: Node<'p, Expr>) -> Looks {
        let Some(path) = whole.path() else {
            return Looks::Value;
        };
        let names: Vec<&Name> = path.map(|(_, name)| name).collect();
        let Some((head, rest)) = names.split_first() else {
            return Looks::Value;
        };
        let resolved = (self.reader.signed.names).resolve(self.ctx.scope, head, rest, Wants::Type);
        if let Resolution::Is(_) = resolved {
            Looks::Type
        } else {
            Looks::Value
        }
    }

    fn type_applied(&mut self, head: Node<'p, Expr>, _: Each<'p, Expr>) -> Looks {
        self.reader.looks_of(head, self.ctx)
    }

    fn type_none(&mut self) -> Looks {
        Looks::Either
    }

    fn type_optional(&mut self, _: Node<'p, Expr>) -> Looks {
        Looks::Type
    }

    fn type_tuple(&mut self, items: Each<'p, Expr>) -> Looks {
        let mut iter = items.into_iter();
        let Some(first) = iter.next() else {
            return Looks::Type;
        };
        let mut looks = self.reader.looks_of(first, self.ctx);
        for item in iter {
            let next = self.reader.looks_of(item, self.ctx);
            looks = match (looks, next) {
                (Looks::Value, _) | (_, Looks::Value) => Looks::Value,
                (Looks::Type, _) | (_, Looks::Type) => Looks::Type,
                (Looks::Either, Looks::Either) => Looks::Either,
            };
        }
        looks
    }

    fn type_refined(&mut self, of: Node<'p, Expr>, _: Node<'p, Expr>) -> Looks {
        self.reader.looks_of(of, self.ctx)
    }

    fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Looks {
        self.reader.looks_both(left, right, self.ctx)
    }

    fn type_meet(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Looks {
        self.reader.looks_both(left, right, self.ctx)
    }

    fn untyped(&mut self, _: Node<'p, Expr>) -> Looks {
        Looks::Value
    }
}

// Each declaration's own types, read once and stored by its symbol.
impl<'a> Reader<'a, Signing> {
    /// Reads the types of every declaration of the layer's own files, and
    /// the op each of `answers`, a provider's definition, defines. `on_fields` holds each
    /// attribute of a field, by its record's name.
    pub(crate) fn sign_all(
        &mut self,
        answers: &[(AnswerId, NodeId<Id<Name>>)],
        on_fields: &[(FieldId, NodeRef)],
        on_records: &[(RecordId, NodeRef)],
    ) {
        // The type of a collection says what such a field does.
        let names = &self.signed.names;
        let is_unique = |at: NodeRef| {
            let record = names.symbol_at(at);
            record.is_some_and(|record| names.is_unique_mark(record))
        };
        let unique = on_fields.iter().copied().filter(|(_, at)| is_unique(*at));
        (self.signed.typing.shapes.0.own_mut().unique).extend(unique);
        self.sign_units();
        self.sign_aliases();
        self.sign_includes();
        let own: Vec<DeclAt> = self.signed.names.decls().collect();
        for decl in &own {
            self.sign_declared(*decl);
        }
        self.sign_answers(answers);
        self.check_provisions(&own);
        self.share_arms(&own);
        self.sign_spread_fields(&own);
        self.sign_from_text(on_records);
    }

    /// Validates each `via from_text` attribute on a record and records its one required text field.
    fn sign_from_text(&mut self, on_records: &[(RecordId, NodeRef)]) {
        let names = &self.signed.names;
        let (symbols, layouts) = (names.symbols(), names.layouts());
        let sigs = Signatures::new(&self.signed.typing.sigs, symbols, layouts);
        let types = &mut self.signed.typing.types;
        let mut found: Vec<(RecordId, Result<FieldId, Reported>)> = Vec::new();
        for &(record, at) in on_records {
            if !names
                .symbol_at(at)
                .is_some_and(|sym| names.is_from_text_mark(sym))
            {
                continue;
            }
            if found.iter().any(|(seen, _)| *seen == record) {
                continue;
            }
            let Some(Ok(laid)) = fair_names::layout::LaidOut::found(layouts, record) else {
                continue;
            };
            let params: Vec<TyId> = symbols
                .under::<TypeParamId>(record)
                .iter()
                .map(|p| types.param(*p))
                .collect();
            let mut required: Vec<(FieldId, TyId)> = Vec::new();
            let mut broken = false;
            for member in laid.members() {
                if layouts.has_default(member.member) {
                    continue;
                }
                let Ok(stated) = sigs.of(member.member) else {
                    broken = true;
                    break;
                };
                let ty = types.through_spreads(sigs, (record, &params), member.through(), *stated);
                if types.ty(ty).rests_on().is_some() {
                    broken = true;
                    break;
                }
                required.push((member.member, ty));
            }
            if broken {
                continue;
            }
            let valid = match required.as_slice() {
                [(field, ty)] if *types.bare(*ty) == TyForm::Base(kinds::BaseOf(Base::Text)) => {
                    Ok(*field)
                }
                _ => {
                    let what = CitedText::new().cite(symbols.path(record.symbol())).text(
                        " carries `via from_text`, which requires a record with one field \
                             without a default, of type `text` or a refinement of it",
                    );
                    Err(Reported::new(
                        error_code!(TypesCode::Form),
                        self.files.span(at),
                        what.into(),
                    ))
                }
            };
            found.push((record, valid));
        }
        (self.signed.typing.shapes.0.own_mut().from_text).extend(found);
    }

    /// Reads the type of each field a variant of `own` takes through a
    /// spread, with the type arguments the spreads on the way give.
    fn sign_spread_fields(&mut self, own: &[DeclAt]) {
        let names = &self.signed.names;
        let (symbols, layouts) = (names.symbols(), names.layouts());
        let sigs = Signatures::new(&self.signed.typing.sigs, symbols, layouts);
        let types = &mut self.signed.typing.types;
        let mut read = Vec::new();
        let mut variants: Vec<VariantId> = Vec::new();
        for decl in own {
            if let Some(of) = EnumId::of(decl.symbol()) {
                variants.extend(symbols.variants(of));
            } else if let Some(op) = OpId::of(decl.symbol()) {
                variants.extend(symbols.under::<VariantId>(VariantOwner::Op(op)));
            }
        }
        for variant in variants {
            let Some(Ok(laid)) = layouts.payload(variant) else {
                continue;
            };
            for member in laid.members() {
                let Some((first, rest)) = member.through().split_first() else {
                    continue;
                };
                let (Some(spread), Ok(stated)) = (sigs.spread(*first), sigs.of(member.member))
                else {
                    continue;
                };
                let TyForm::Record(kinds::RecordOf { of, args }) = types.bare(spread).clone()
                else {
                    continue;
                };
                let ty = types.through_spreads(sigs, (of, &args), rest, *stated);
                if ty != *stated {
                    read.push((variant, member.member, ty));
                }
            }
        }
        for (variant, field, ty) in read {
            self.signed
                .typing
                .sigs
                .state_spread_field(variant, field, ty);
        }
    }

    /// Gives every op of `own` that writes a variant in place the arm of
    /// the first such variant of its shape, its name and its fields' names
    /// and types: a variant an op's result writes is a type by its shape.
    fn share_arms(&mut self, own: &[DeclAt]) {
        type Shape = (Name, Vec<(Name, Option<TyId>)>);
        let mut first: BTreeMap<Shape, VariantId> = BTreeMap::new();
        for decl in own {
            let Some(op) = OpId::of(decl.symbol()) else {
                continue;
            };
            let Some(sig) = self.signed.typing.sigs.get(op).cloned() else {
                continue;
            };
            let Some(result) = sig.result else {
                continue;
            };
            let arms: Vec<TyId> = match self.signed.typing.types.kind(result.ty) {
                TyForm::Sum(sum) => sum.0.to_vec(),
                TyForm::Base(_)
                | TyForm::Quantity(_)
                | TyForm::Opaque(_)
                | TyForm::Record(_)
                | TyForm::Enum(_)
                | TyForm::Arm(_)
                | TyForm::None(_)
                | TyForm::Optional(_)
                | TyForm::Listed(_)
                | TyForm::Map(_)
                | TyForm::Tuple(_)
                | TyForm::Param(_)
                | TyForm::Refined(_)
                | TyForm::Ref(_)
                | TyForm::Met(_)
                | TyForm::Var(_)
                | TyForm::Error(_) => vec![result.ty],
            };
            let mut shared = Vec::with_capacity(arms.len());
            for arm in arms {
                let TyForm::Arm(arm_of) = self.signed.typing.types.kind(arm) else {
                    shared.push(arm);
                    continue;
                };
                let variant = arm_of.0;
                let symbols = self.signed.names.symbols();
                let layouts = self.signed.names.layouts();
                let fields = (layouts.payload_fields(variant))
                    .and_then(Result::ok)
                    .into_iter()
                    .flatten()
                    .map(|field| {
                        (
                            symbols.get(field).name().clone(),
                            self.signed.typing.sigs.get(field).copied(),
                        )
                    })
                    .collect();
                let shape = (symbols.get(variant).name().clone(), fields);
                let one = *first.entry(shape).or_insert(variant);
                shared.push(self.signed.typing.types.arm(one));
            }
            let ty = self.signed.typing.types.sum(shared);
            if ty != result.ty {
                let result = Some(OpValue { ty, ..result });
                self.signed.typing.sigs.state(op, OpSig { result, ..sig });
            }
        }
    }

    /// Reads the type written for each member of the kind `V` that
    /// declaring put under `owner`, and states it.
    fn members<V, N>(&mut self, owner: V::Owner)
    where
        V: OwnedSym + SignTable<Sig = TyId, At = TypedAt<N>>,
        V::Owner: Into<Sym>,
        N: Stored,
    {
        let symbols = self.signed.names.symbols();
        let listed: Vec<(V, TypedAt<N>)> = (symbols.under::<V>(owner).iter())
            .map(|id| (*id, symbols.at(*id)))
            .collect();
        for (id, at) in listed {
            let written = at.ty;
            let ty = self.read_at(
                written,
                self.ctx(
                    NodeId {
                        file: at.name.file,
                        slot: Slot::from(written),
                    },
                    id.symbol(),
                ),
            );
            self.signed.typing.sigs.state(id, ty);
        }
    }

    fn typed<V: SignTable<Sig = TyId>>(&mut self, of: V, ty: Node<'a, Expr>) {
        let ty = self.read(ty, self.ctx(ty.at(), of.symbol()));
        self.signed.typing.sigs.state(of, ty);
    }
}

/// What a declaration of the kind `V` states of its types, read from the
/// form that declares it and stored by its symbol.
pub(crate) trait DeclSigns<V>: Stored {
    /// Reads the types the declaration `of` at `at` states.
    fn sign(reader: &mut Reader<'_, Signing>, of: V, at: NodeId<Id<Self>>);
}

/// Signs a declaration by its kind, through the form that declares the
/// kind: a kind whose form signs nothing fails to compile.
macro_rules! sign_declared {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        impl Reader<'_, Signing> {
            /// Reads the types the declaration `decl` states, by its kind.
            pub(crate) fn sign_declared(&mut self, decl: DeclAt) {
                match decl {
                    $($(
                        DeclAt::$kind(id, at) => <$decl as DeclSigns<$view>>::sign(self, id, at),
                    )?)*
                }
            }
        }
    };
}

with_kinds!(sign_declared);

impl DeclSigns<RecordId> for RecordDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: RecordId, at: NodeId<Id<RecordDecl>>) {
        let files = reader.files;
        let Some(decl) = files.node(at) else {
            return;
        };
        if decl.head().is_ok() {
            reader.sign_record(of, decl);
        }
    }
}

impl DeclSigns<EnumId> for EnumDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: EnumId, at: NodeId<Id<EnumDecl>>) {
        let variants = reader.signed.names.symbols().variants(of).to_vec();
        let files = reader.files;
        let written = files.node(at).into_iter().flat_map(Node::variants);
        let mut spreads = written.map(|written| written.spreads().collect::<Vec<_>>());
        for variant in variants {
            reader.variant(variant, spreads.next().unwrap_or_default());
        }
    }
}

// Every alias is signed before any other line, after those it names.
impl DeclSigns<AliasId> for AliasDecl {
    fn sign(_: &mut Reader<'_, Signing>, _: AliasId, _: NodeId<Id<AliasDecl>>) {}
}

impl DeclSigns<UnitId> for UnitDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: UnitId, _: NodeId<Id<UnitDecl>>) {
        let ty = match reader.measured(of) {
            Ok(ty) => ty,
            Err(why) => reader.signed.typing.types.error(why),
        };
        reader.signed.typing.sigs.state(of, ty);
    }
}

impl DeclSigns<ConstId> for ConstDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: ConstId, at: NodeId<Id<ConstDecl>>) {
        let files = reader.files;
        let head = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(ty) = head.map(InStore::<ConstHead>::ty) {
            reader.typed(of, ty);
        }
    }
}

impl DeclSigns<VarId> for VarDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: VarId, at: NodeId<Id<VarDecl>>) {
        let files = reader.files;
        let head = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(ty) = head.map(InStore::<TypedName>::ty) {
            reader.typed(of, ty);
        }
    }
}

impl DeclSigns<FnId> for FnDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: FnId, at: NodeId<Id<FnDecl>>) {
        let files = reader.files;
        let sig = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(sig) = sig {
            reader.signature(of, sig.result());
        }
    }
}

impl DeclSigns<EffectId> for EffectDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: EffectId, at: NodeId<Id<EffectDecl>>) {
        let files = reader.files;
        let head = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(head) = head {
            reader.signature(of, head.sig().result());
        }
    }
}

impl DeclSigns<OpId> for OpDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: OpId, at: NodeId<Id<OpDecl>>) {
        let files = reader.files;
        let head = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(head) = head {
            reader.sign_op(of, at.file, head);
        }
    }
}

impl DeclSigns<MethodId> for MethodDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: MethodId, at: NodeId<Id<MethodDecl>>) {
        let files = reader.files;
        let Some(decl) = files.node(at) else { return };
        let Ok(head) = decl.head() else { return };
        reader.sign_method(of, decl, head.result());
    }
}

impl DeclSigns<ProvisionId> for ProvidesDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: ProvisionId, at: NodeId<Id<ProvidesDecl>>) {
        let files = reader.files;
        let head = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(ty) = head.map(InStore::<ProvidesHead>::of) {
            reader.sign_provision(of, ty);
        }
    }
}

// A definition states the op its name names, which its provision's
// interface gives once every provision is signed.
impl DeclSigns<AnswerId> for AnswerDecl {
    fn sign(_: &mut Reader<'_, Signing>, _: AnswerId, _: NodeId<Id<AnswerDecl>>) {}
}

impl DeclSigns<ValueId> for ValueDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: ValueId, at: NodeId<Id<ValueDecl>>) {
        let files = reader.files;
        let head = files.node(at).and_then(|decl| decl.head().ok());
        if let Some(record) = head.map(|head| head.record().last()) {
            reader.sign_value(of, record);
        }
    }
}

/// Forms whose declaration states no type of its own. A machine's line is
/// read once every other type is.
macro_rules! unsigned {
    ($( $decl:ident: $id:ident, )*) => {$(
        impl DeclSigns<$id> for $decl {
            fn sign(_: &mut Reader<'_, Signing>, _: $id, _: NodeId<Id<$decl>>) {}
        }
    )*};
}

unsigned! {
    SectionDecl: SectionId,
    SubsetDecl: SubsetId,
    MachineDecl: MachineId,
    RuleDecl: RuleId,
    InterfaceDecl: InterfaceId,
    ComponentDecl: ComponentId,
}

impl<'a> Reader<'a, Signing> {
    /// Reads the type each include of the layer's own interfaces names, at
    /// its arguments, before any type that meets interfaces reads them.
    fn sign_includes(&mut self) {
        let own: Vec<InterfaceId> = (self.signed.names.symbols().ids())
            .filter_map(InterfaceId::of)
            .collect();
        let files = self.files;
        for interface in own {
            let decl = self.signed.names.symbols().at(interface);
            if !self.files.parsed().holds(decl.file) {
                continue;
            }
            for include in files.node(decl).into_iter().flat_map(Node::includes) {
                let ctx = self.ctx(include.at(), interface.symbol());
                self.read(include, ctx);
            }
        }
    }

    fn sign_record(&mut self, of: RecordId, decl: Node<'a, RecordDecl>) {
        let (file, symbol) = (decl.at().file, of.symbol());
        self.members::<FieldId, fair_syntax::Member>(FieldOwner::Record(of));
        for spread in decl.spreads() {
            let ctx = self.ctx(spread.at(), symbol);
            self.read(spread, ctx);
        }
        let invariant = decl.head().ok().and_then(InStore::invariant);
        if let Some(pred) = invariant {
            let scope = self
                .signed
                .names
                .reads_in(file, self.signed.names.scopes().inside(symbol));
            let params = self
                .signed
                .names
                .symbols()
                .under::<TypeParamId>(of)
                .to_vec();
            let own: Vec<_> = params
                .into_iter()
                .map(|param| self.signed.typing.types.param(param))
                .collect();
            let whole = self.signed.typing.types.record(of, own);
            let shapes = self.signed.typing.shapes.0.own_mut();
            let refine = shapes.refines.alloc(Refine {
                of: whole,
                pred: pred.at(),
                scope,
                stated_by: symbol,
                apart_by: Box::default(),
            });
            shapes.invariants.insert(of, refine);
        }
    }

    /// Reads the type of each field a variant carries.
    fn variant(&mut self, variant: VariantId, spreads: Vec<Node<'a, Expr>>) {
        self.members::<FieldId, fair_syntax::Member>(FieldOwner::Variant(variant));
        for spread in spreads {
            let ctx = self.ctx(spread.at(), variant.symbol());
            self.read(spread, ctx);
        }
    }

    /// Reads the parameters of a function or an effect, then what it gives.
    fn signature<V>(&mut self, of: V, result: Option<Node<'a, Expr>>)
    where
        V: SignTable<Sig = FnSig> + Into<Routine>,
    {
        let symbol = of.symbol();
        let routine: Routine = of.into();
        let params: Vec<_> = {
            let symbols = self.signed.names.symbols();
            symbols
                .under::<ParamId>(routine)
                .iter()
                .map(|id| (*id, symbols.at(*id)))
                .collect()
        };
        let mut signed_params = Vec::with_capacity(params.len());
        for (id, at) in params {
            if let Some(written) = at.ty {
                let ty = self.read_at(
                    written,
                    self.ctx(
                        NodeId {
                            file: at.name.file,
                            slot: Slot::from(written),
                        },
                        id.symbol(),
                    ),
                );
                self.signed.typing.sigs.state(id, ty);
            }
            signed_params.push(id);
        }
        let result = result.map(|ty| self.read(ty, self.ctx(ty.at(), symbol)));
        self.signed.typing.sigs.state(
            of,
            FnSig {
                params: signed_params,
                result,
            },
        );
    }

    /// Reads the parameters and result of an inherent op, validates receiver
    /// semantics and spread-field collisions, and states its [`MethodSig`].
    fn sign_method(
        &mut self,
        of: MethodId,
        decl: Node<'a, MethodDecl>,
        result: Option<Node<'a, Expr>>,
    ) {
        let symbol = of.symbol();
        let owner = self.signed.names.symbols().owner(of);
        // Reject inherent ops on transparent `type Alias = Target` aliases (only
        // `record`, `enum`, and opaque `type` declarations own inherent ops).
        if let Provider::Alias(alias) = owner {
            let is_transparent = self
                .files
                .node(self.signed.names.symbols().at(alias))
                .and_then(|node| node.head().ok())
                .is_some_and(|head| head.of().is_some());
            if is_transparent {
                let symbols = self.signed.names.symbols();
                let what = CitedText::new().cite(symbols.path(alias.symbol())).text(
                    " is a type alias, not a record, enum, or opaque type: declare inherent \
                         ops on the underlying type or make it opaque",
                );
                let span = self.files.span(decl.at());
                let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
                self.signed.names.break_symbol(symbol, why);
            }
        }
        // Reject collision with a field inherited via `...spread` on a record.
        if let Provider::Record(record) = owner {
            let method_name = self.signed.names.symbols().get(of).name().clone();
            let collided = match self.signed.names.layouts().field(record, &method_name) {
                Resolution::Is(field) => Some(field),
                _ => None,
            };
            if let Some(field) = collided {
                let symbols = self.signed.names.symbols();
                let what = CitedText::new()
                    .cite(symbols.path(record.symbol()))
                    .text(" already has a field `")
                    .text(method_name.as_str())
                    .text("` (from ")
                    .cite(symbols.path(field.symbol()))
                    .text(") and declares an inherent op of the same name");
                let span = self.files.span(decl.at());
                let why = Reported::new(error_code!(NamesCode::Twice), span, what.into());
                self.signed.names.break_symbol(symbol, why);
            }
        }
        let receiver_ty = self.providing(owner);
        let routine = Routine::Method(of);
        let raw_params: Vec<_> = {
            let symbols = self.signed.names.symbols();
            symbols
                .under::<ParamId>(routine)
                .iter()
                .map(|id| (*id, symbols.get(*id).name().clone(), symbols.at(*id)))
                .collect()
        };
        let mut params = Vec::with_capacity(raw_params.len());
        let mut has_receiver = false;
        for (idx, (id, name, at)) in raw_params.into_iter().enumerate() {
            let ty = match at.ty {
                Some(written) => self.read_at(
                    written,
                    self.ctx(
                        NodeId {
                            file: at.name.file,
                            slot: Slot::from(written),
                        },
                        id.symbol(),
                    ),
                ),
                None if idx == 0 && name.as_str() == "self" => {
                    has_receiver = true;
                    receiver_ty
                }
                None => {
                    let what = CitedText::new()
                        .text("parameter `")
                        .text(name.as_str())
                        .text("` requires a type annotation; only a leading `self` receiver may omit its type");
                    self.fail(error_code!(TypesCode::Form), at.name.into(), what)
                }
            };
            self.signed.typing.sigs.state(id, ty);
            params.push(id);
        }
        let result = result.map(|ty| self.read(ty, self.ctx(ty.at(), symbol)));
        let framed = decl.frame().is_some();
        self.signed.typing.sigs.state(
            of,
            MethodSig {
                params,
                has_receiver,
                result,
                framed,
            },
        );
    }

    fn sign_op(&mut self, of: OpId, file: FileId, head: InStore<'a, OpHead>) {
        let symbol = of.symbol();
        let flow = Flow::of;
        let raw_inputs: Vec<_> = head.inputs().collect();
        let multi = raw_inputs.len() >= 2;
        let mut seen_names: std::collections::BTreeSet<Name> = std::collections::BTreeSet::new();
        let mut inputs = Vec::with_capacity(raw_inputs.len());
        for input in raw_inputs {
            let name = input.name().map(|node| {
                let text = node.name().clone();
                if let Some(word) = FormLocal::reserved(&text) {
                    self.fail(
                        error_code!(TypesCode::Form),
                        node.at(),
                        CitedText::new()
                            .text("`")
                            .text(text.as_str())
                            .text("` is the word for ")
                            .text(word.stands_for())
                            .text(", so no parameter takes the name: rename it"),
                    );
                } else if !seen_names.insert(text.clone()) {
                    self.fail(
                        error_code!(TypesCode::Form),
                        node.at(),
                        CitedText::new()
                            .text("the op already has a parameter named `")
                            .text(text.as_str())
                            .text("`"),
                    );
                }
                text
            });
            if multi && name.is_none() {
                self.fail(
                    error_code!(TypesCode::Form),
                    input.ty().at(),
                    CitedText::from(
                        "an op taking more than one value names each parameter, `name: Type`",
                    ),
                );
            }
            inputs.push(OpParam {
                name,
                value: OpValue {
                    ty: self.read(input.ty(), self.ctx(input.ty().at(), symbol)),
                    flow: flow(input.streams()),
                },
            });
        }
        let inputs: Box<[OpParam]> = inputs.into();
        let result = head.result().map(|result| {
            let mut arms: Vec<TyId> = Vec::new();
            let typed = result.gives().ty();
            arms.extend(typed.map(|ty| self.read(ty, self.ctx(ty.at(), symbol))));
            let variants = self
                .signed
                .names
                .symbols()
                .under(VariantOwner::Op(of))
                .to_vec();
            let mut written = result.gives().variants();
            for variant in variants {
                let spreads = written.next().map(|one| one.spreads().collect());
                self.variant(variant, spreads.unwrap_or_default());
                arms.push(self.signed.typing.types.arm(variant));
            }
            OpValue {
                ty: self.signed.typing.types.sum(arms),
                flow: flow(result.streams()),
            }
        });
        let reads_this = (head.reads()).is_some_and(|path| self.op_reads(file, &PathAt::of(path)));
        let writes = self.op_writes(file, &inputs, head.writes());
        self.signed.typing.sigs.state(
            of,
            OpSig {
                inputs,
                result,
                reads_this,
                writes,
            },
        );
    }

    /// Whether `reads PATH` on an op's line names `this`, the value that
    /// answers, which is the one place an op's line reads: its input it
    /// reads always.
    fn op_reads(&mut self, file: FileId, path: &PathAt) -> bool {
        let head = path.head().1;
        let this: &str = FormLocal::This.into();
        // The path is the op's form's.
        for slot in path.slots() {
            if self.signed.names.is_open(NodeId { file, slot }) {
                self.settle_name(file, slot, Named::Form);
            }
        }
        let reads = head.as_str() == this && path.alone().is_some();
        if !reads {
            let at = NodeId {
                file,
                slot: path.head().0,
            };
            let what = "an op's line reads `this`, the value that answers, and its input always";
            self.fail(error_code!(TypesCode::Form), at, what);
        }
        reads
    }

    /// Reads the interface a provision names and the type that provides
    /// it, at its own type parameters.
    fn sign_provision(&mut self, of: ProvisionId, ty: Node<'a, Expr>) {
        let symbol = of.symbol();
        let interface = self.read(ty, self.ctx(ty.at(), symbol));
        let node = ty.at();
        let interface = match self.signed.typing.types.kind(interface) {
            TyForm::Met(met) if met.0.len() == 1 => interface,
            TyForm::Error(kinds::Error(_)) => interface,
            _ => {
                let what = CitedText::new()
                    .text("a `provides` line names one interface, and ")
                    .then(
                        &self
                            .signed
                            .typing
                            .types
                            .said(interface, self.signed.names.symbols()),
                    )
                    .text(" is none");
                self.fail(error_code!(TypesCode::Form), node, what)
            }
        };
        let owner = self.signed.names.symbols().owner(of);
        let provider = self.providing(owner);
        match ProviderHead::of(self.signed.typing.types.kind(provider)) {
            Some(_) => {}
            None if self.signed.typing.types.kind(provider).is_error() => {}
            None => {
                let what = CitedText::new()
                    .text(
                        "a type that provides an interface is a record, an enum, an opaque type, \
                         or an alias of one of those, a list, a set, a map or a scalar, and ",
                    )
                    .then(
                        &self
                            .signed
                            .typing
                            .types
                            .said(provider, self.signed.names.symbols()),
                    )
                    .text(" is none");
                self.fail(error_code!(TypesCode::Provides), node, what);
            }
        }
        self.signed.typing.sigs.state(
            of,
            ProvisionSig {
                interface,
                provider,
            },
        );
    }

    /// Gives each definition the op its name names among the ops of its
    /// provision's interface, and states it. One it names no op for rests
    /// on why: its provision's interface did not read, or has no such op.
    fn sign_answers(&mut self, answers: &[(AnswerId, NodeId<Id<Name>>)]) {
        for (answer, name) in answers {
            let at = NodeRef::from(*name);
            let NodeId { file, slot } = at;
            let provision = self.signed.names.symbols().owner(*answer);
            let stated = self
                .signed
                .typing
                .sigs
                .get(provision)
                .map(|sig| sig.interface);
            let interface = stated.and_then(|ty| {
                self.signed
                    .typing
                    .types
                    .kind(ty)
                    .as_interface()
                    .map(|(of, _)| of)
            });
            let Some(interface) = interface else {
                self.settle_name(file, slot, Named::Unread);
                let why = stated.and_then(|ty| {
                    let TyForm::Error(error) = self.signed.typing.types.kind(ty) else {
                        return None;
                    };
                    Some(error.0.clone())
                });
                let declared = NodeRef::from(self.signed.names.symbols().at(*answer));
                let why = why.unwrap_or_else(|| self.unsigned(answer.symbol(), declared));
                self.signed.names.break_symbol(answer.symbol(), why);
                continue;
            };
            let written = self.signed.names.symbols().get(*answer).name().clone();
            let found = (self.signed.names.layouts().op(interface, &written))
                .missed_as(|miss| self.signed.names.missed(at, &written, miss));
            let never_later = || {
                let what = "a layout's member is never left for later";
                let span = self.files.span(at);
                Reported::new(error_code!(NamesCode::Internal), span, what.into())
            };
            let is = match found.symbol_or(never_later) {
                Ok(op) => {
                    self.signed.typing.sigs.state(*answer, AnswerSig { op });
                    Named::Names(op.symbol())
                }
                Err(shown) => {
                    self.signed
                        .names
                        .break_symbol(answer.symbol(), shown.clone());
                    Named::Missed(shown)
                }
            };
            self.settle_name(file, slot, is);
        }
    }

    /// Puts each provision of `own` in the provision table, but one in a
    /// folder of neither its type nor its interface, one whose interface
    /// has a stream op or a field's name for an op, one whose interface
    /// includes one its type does not provide, and one whose instances
    /// overlap an earlier provision's of the same interface, which it
    /// refuses.
    fn check_provisions(&mut self, own: &[DeclAt]) {
        let symbols = self.signed.names.symbols();
        let provisions = (own.iter()).filter_map(|decl| {
            let id = ProvisionId::of(decl.symbol())?;
            Some((id, NodeRef::from(symbols.at(id))))
        });
        for (provision, at) in provisions.collect::<Vec<_>>() {
            let Some(sig) = self.signed.typing.sigs.get(provision).cloned() else {
                continue;
            };
            let Some((interface, _)) = self.signed.typing.types.kind(sig.interface).as_interface()
            else {
                continue;
            };
            if let Some(what) = self.provision_fault(provision, &sig, interface, at) {
                self.fail(error_code!(TypesCode::Provides), at, what);
                continue;
            }
            let provided = self.signed.typing.shapes.provide(
                provision,
                (&sig, &self.signed.typing.types),
                &self.signed.typing.sigs,
            );
            let Err(earlier) = provided else {
                continue;
            };
            let said = |ty| {
                self.signed
                    .typing
                    .types
                    .said(ty, self.signed.names.symbols())
            };
            let other = self
                .signed
                .typing
                .sigs
                .get(earlier)
                .map(|other| said(other.provider));
            let mut what = CitedText::new()
                .then(&said(sig.provider))
                .text(" provides ")
                .cite(self.signed.names.symbols().path(interface.symbol()))
                .text(" twice, here and in the provision of ");
            if let Some(other) = &other {
                what = what.then(other);
            }
            what = what.text(": one value has one definition of each op");
            self.fail(error_code!(TypesCode::Provides), at, what);
        }
    }

    /// What the provision `provision` of `interface` may not state, where
    /// it states something it may not.
    fn provision_fault(
        &mut self,
        provision: ProvisionId,
        sig: &ProvisionSig,
        interface: InterfaceId,
        at: NodeRef,
    ) -> Option<CitedText<Cited>> {
        let symbols = self.signed.names.symbols();
        // A provision stands with its type or with its interface.
        let here = symbols.module_of(provision);
        let of_interface = symbols.module_of(interface);
        let head = ProviderHead::of(self.signed.typing.types.kind(sig.provider));
        let of_type = (head.and_then(ProviderHead::declared)).map(|of| symbols.module_of(of));
        if here != of_interface && Some(here) != of_type {
            let mut out = CitedText::from("a provision stands in the folder of its type, ");
            out = match of_type {
                Some(module) => out.cite(symbols.path(module)),
                None => out.text("no folder"),
            };
            return Some(
                out.text(", or of its interface, ")
                    .cite(symbols.path(of_interface))
                    .text(", and this is in ")
                    .cite(symbols.path(here)),
            );
        }
        let ops = self.signed.records().laid(interface)?;
        for op in ops.members() {
            let Some(op_sig) = self.signed.typing.sigs.get(op.member) else {
                continue;
            };
            let streams = op_sig
                .inputs
                .iter()
                .map(|param| param.value)
                .chain(op_sig.result)
                .any(|value| value.flow.streams());
            if streams {
                return Some(
                    CitedText::new()
                        .cite(symbols.path(interface.symbol()))
                        .text(" has the stream op ")
                        .cite(symbols.path(op.member.symbol()))
                        .text(
                            ", which a component serves over a flow: a type provides an interface \
                             of values",
                        ),
                );
            }
            let name = symbols.get(op.member).name();
            let layouts = self.signed.names.layouts();
            let field = head.and_then(|head| head.field_named(name, layouts, symbols));
            if let Some(holder) = field {
                return Some(
                    CitedText::new()
                        .cite(symbols.path(holder))
                        .text(" has a field `")
                        .text(name.as_str())
                        .text("` and provides ")
                        .cite(symbols.path(interface.symbol()))
                        .text(", which has an op of that name: `x.")
                        .text(name.as_str())
                        .text("` would read two ways"),
                );
            }
            let provider_owner = symbols.owner(provision);
            if let Some(method) = symbols.named::<MethodId>(provider_owner, name) {
                return Some(
                    CitedText::new()
                        .cite(symbols.path(provider_owner.symbol()))
                        .text(" declares an inherent op ")
                        .cite(symbols.path(method.symbol()))
                        .text(" and provides ")
                        .cite(symbols.path(interface.symbol()))
                        .text(", which has an op of the same name: `x.")
                        .text(name.as_str())
                        .text("` would read two ways"),
                );
            }
        }
        let spreads: Vec<InterfaceId> = ops.spreads().copied().collect();
        let _ = at;
        self.include_fault(provision, sig, interface, spreads)
    }

    /// The first of `spreads`, the interfaces the provided one includes,
    /// that the type does not provide at the type arguments the include
    /// gives it, said as `interface`'s fault.
    fn include_fault(
        &mut self,
        provision: ProvisionId,
        sig: &ProvisionSig,
        interface: InterfaceId,
        spreads: Vec<InterfaceId>,
    ) -> Option<CitedText<Cited>> {
        let symbols = self.signed.names.symbols();
        // A provider of an interface provides each it includes, at the
        // type arguments the include gives it.
        let owned = symbols
            .under::<ProvisionId>(symbols.owner(provision))
            .to_vec();
        for included in spreads {
            let at_args = self.included_at(sig.interface, included);
            let provides = |of: TyId| match at_args {
                Some(asked) => of == asked,
                None => (self.signed.typing.types.kind(of).as_interface())
                    .is_some_and(|(of, _)| of == included),
            };
            let given: Vec<TyId> = (owned.iter())
                .filter_map(|one| self.signed.typing.sigs.get(*one))
                .map(|one| one.interface)
                .collect();
            if given.iter().any(|of| provides(*of)) {
                continue;
            }
            let symbols = self.signed.names.symbols();
            let any_args = (given.iter())
                .filter_map(|of| self.signed.typing.types.kind(*of).as_interface())
                .any(|(of, _)| of == included);
            return Some(match at_args {
                Some(asked) if any_args => {
                    let asked_said = self.signed.typing.types.said(asked, symbols);
                    CitedText::new()
                        .cite(symbols.path(interface.symbol()))
                        .text(" includes ")
                        .then(&asked_said)
                        .text(", which the type provides at other type arguments: state provides ")
                        .then(&asked_said)
                        .text(" too")
                }
                Some(_) | None => CitedText::new()
                    .cite(symbols.path(interface.symbol()))
                    .text(" includes ")
                    .cite(symbols.path(included.symbol()))
                    .text(", which the type does not provide: state `provides ")
                    .text(symbols.get(included).name().as_str())
                    .text("` too"),
            });
        }
        None
    }

    /// The places an op's line says it changes: `this`, or a path of
    /// fields under one of its inputs, read of that parameter's record.
    fn op_writes(
        &mut self,
        file: FileId,
        inputs: &[OpParam],
        writes: InlineParts<'_, Path>,
    ) -> Box<[OpPlace]> {
        let mut places = Vec::new();
        for path in writes {
            let path = &PathAt::of(path);
            let head = path.head().1;
            let at = NodeId {
                file,
                slot: path.head().0,
            };
            // An error type is reported where it is made.
            let fail = |reader: &mut Self, what: CitedText<Cited>| {
                reader.fail(error_code!(TypesCode::Writes), at, what);
            };
            let this: &str = FormLocal::This.into();
            let matched = inputs
                .iter()
                .enumerate()
                .find(|(_, param)| param.local_name().as_str() == head.as_str());
            match (head.as_str(), matched) {
                (word, _) if word == this && path.alone().is_some() => places.push(OpPlace::This),
                (_, Some((index, param))) => {
                    let mut fields = Vec::new();
                    let mut holder = Some(param.value.ty);
                    for (slot, name) in path.each().skip(1) {
                        let record = holder.and_then(|ty| {
                            let TyForm::Record(record) = self.signed.typing.types.bare(ty) else {
                                return None;
                            };
                            Some(record.of)
                        });
                        let field = record.map(|record| {
                            self.signed
                                .names
                                .layouts()
                                .field(record, name)
                                .or_rests_on()
                        });
                        let field = match field {
                            Some(Ok(Some(field))) => field,
                            // A name under a layout that failed rests on its error.
                            Some(Err(why)) => {
                                self.settle_name(file, slot, Named::Missed(why));
                                break;
                            }
                            Some(Ok(None)) | None => {
                                fail(
                                    self,
                                    CitedText::new()
                                        .text("the op's input has no field `")
                                        .text(name.as_str())
                                        .text("` to write"),
                                );
                                break;
                            }
                        };
                        self.settle_name(file, slot, Named::Names(field.symbol()));
                        holder = self.signed.typing.sigs.get(field).copied();
                        fields.push(field);
                    }
                    places.push(OpPlace::Input(index, fields.into()));
                }
                _ => fail(
                    self,
                    CitedText::from(
                        "an op writes `this`, the value that answers, or a field under one of its inputs",
                    ),
                ),
            }
            // The head is the op's form's, and a member no field read names nothing.
            for slot in path.slots() {
                if self.signed.names.is_open(NodeId { file, slot }) {
                    self.settle_name(file, slot, Named::Form);
                }
            }
        }
        places.into()
    }

    /// A declared value is of its record, where its record takes no type
    /// arguments. One whose record takes some, or whose record does not
    /// resolve, the stage that types expressions solves, with the type its
    /// items give.
    fn sign_value(&mut self, value: ValueId, record: NodeRef) {
        let symbols = self.signed.names.symbols();
        let Some(named) = self.signed.names.symbol_at(record) else {
            return;
        };
        let of = self.signed.names.layouts().named(named).ok();
        if let Some(of) = of.and_then(RecordId::of)
            && symbols.under::<TypeParamId>(of).is_empty()
        {
            let ty = self.signed.typing.types.record(of, Vec::new());
            self.signed.typing.sigs.state(value, ValueSig::Stated(ty));
        }
    }

    /// The parameters `generic` declares, each as its own type.
    fn own_params(&mut self, generic: impl Into<Generic>) -> Vec<TyId> {
        let params = self
            .signed
            .names
            .symbols()
            .under::<TypeParamId>(generic)
            .to_vec();
        params
            .into_iter()
            .map(|param| self.signed.typing.types.param(param))
            .collect()
    }
}

/// The type std's record `of` is by its role, given `args` whose count
/// fits it, read at `at`.
struct OfRole<'r, 'a, 'x, S> {
    reader: &'r mut Reader<'a, S>,
    of: RecordId,
    args: &'x [Node<'a, Expr>],
    at: (NodeRef, Ctx),
}

impl<'a, S> OfRole<'_, 'a, '_, S> {
    /// The one argument given, or else its parameter's default, with
    /// where it is read.
    fn arg(&self) -> Option<(Node<'a, Expr>, Ctx)> {
        if let Some(arg) = self.args.first() {
            return Some((*arg, self.at.1));
        }
        let param = *self
            .reader
            .signed
            .names
            .symbols()
            .under::<TypeParamId>(self.of)
            .first()?;
        self.reader.default_written(param)
    }

    /// The collection `made` makes of the arguments read as types, each
    /// not written its parameter's default, or the record itself where
    /// they are not the ones `made` takes, unless its key does not tell
    /// values apart.
    fn collection(&mut self, made: impl FnOnce(&mut Types, &[TyId]) -> Option<TyId>) -> TyId {
        let (node, ctx) = self.at;
        let reader = &mut *self.reader;
        let args: Vec<TyId> = self.args.iter().map(|arg| reader.read(*arg, ctx)).collect();
        let args = reader.defaulted(self.of, args);
        // Std declares each with the type parameters it reads.
        let made = made(&mut reader.signed.typing.types, &args)
            .unwrap_or_else(|| reader.signed.typing.types.record(self.of, args));
        let compared =
            Relation::new(&reader.signed.typing.types, reader.signed.records()).unequal_key(made);
        match compared {
            Some(compared) => {
                let said = reader
                    .signed
                    .typing
                    .types
                    .said(compared, reader.signed.names.symbols());
                let what = unequal_key(&said);
                reader.fail(error_code!(TypesCode::Interface), node, what)
            }
            None => reader.apart(made),
        }
    }

    /// The reference `made` is, or its error.
    fn refer(&mut self, made: Result<RefTy, TyId>) -> TyId {
        match made {
            Ok(reference) => self.reader.signed.typing.types.reference(reference),
            Err(error) => error,
        }
    }

    /// The error of a role whose type parameters std states otherwise than
    /// the checker reads them.
    fn unread(&mut self) -> TyId {
        let what = CitedText::new()
            .text("std's ")
            .cite(self.reader.signed.names.symbols().path(self.of.symbol()))
            .text(" states type parameters the checker does not read");
        (self.reader).fail(error_code!(TypesCode::Arity), self.at.0, what)
    }

    /// The type `role` makes of the arguments.
    fn read(&mut self, role: TypeRole) -> TyId {
        match role {
            TypeRole::List => self.collection(|types, args| match args {
                [one] => Some(types.list(*one)),
                _ => None,
            }),
            TypeRole::Set => self.collection(|types, args| match args {
                [one] => Some(types.set(*one)),
                _ => None,
            }),
            TypeRole::Map => self.collection(|types, args| match args {
                [key, value] => Some(types.map(*key, *value)),
                _ => None,
            }),
            TypeRole::Type => {
                let of = match self.arg() {
                    Some((arg, ctx)) => TypeOf::Is(self.reader.read(arg, ctx)),
                    None => TypeOf::Any,
                };
                self.refer(Ok(RefTy::Type(of)))
            }
            TypeRole::Template => {
                let made = match self.arg() {
                    Some((arg, ctx)) => {
                        (self.reader.holes(arg, ctx)).map(|of| RefTy::Template(Holes::Of(of)))
                    }
                    None => Ok(RefTy::Template(Holes::Stated)),
                };
                self.refer(made)
            }
            TypeRole::Condition => match self.arg() {
                Some(_) => self.unread(),
                None => self.refer(Ok(RefTy::Condition)),
            },
            TypeRole::Check => match self.arg() {
                Some(_) => self.unread(),
                None => self.refer(Ok(RefTy::Check)),
            },
            TypeRole::Bool => self.reader.signed.typing.types.base(Base::Bool),
            TypeRole::Int => self
                .reader
                .signed
                .typing
                .types
                .base(Base::Num(NumBase::Int)),
            TypeRole::Ratio => self
                .reader
                .signed
                .typing
                .types
                .base(Base::Num(NumBase::Ratio)),
            TypeRole::Time => self
                .reader
                .signed
                .typing
                .types
                .base(Base::Num(NumBase::Time)),
            TypeRole::Duration => self
                .reader
                .signed
                .typing
                .types
                .base(Base::Num(NumBase::Duration)),
            TypeRole::Text => self.reader.signed.typing.types.base(Base::Text),
        }
    }

    /// The type `role` makes of the arguments, where it names a node, a
    /// kind of node or a member.
    fn read_name(&mut self, role: NameRole) -> TyId {
        match role {
            NameRole::Name => {
                let Some((arg, ctx)) = self.arg() else {
                    return self.refer(Ok(RefTy::Name(NameTarget::Any)));
                };
                let reader = &mut *self.reader;
                match reader.named_records(arg, ctx) {
                    Ok(named) => reader
                        .signed
                        .typing
                        .types
                        .names(named, reader.signed.names.layouts()),
                    Err(error) => error,
                }
            }
            NameRole::Kind => {
                let Some((arg, ctx)) = self.arg() else {
                    return self.unread();
                };
                let made = self.reader.kinds(arg, ctx).map(RefTy::Kind);
                self.refer(made)
            }
            NameRole::Member => {
                let Some((arg, ctx)) = self.arg() else {
                    return self.unread();
                };
                let made = self.reader.member(arg, ctx).map(RefTy::Member);
                self.refer(made)
            }
        }
    }
}

/// The type a name that names `found` is, given `args`, read at `at`.
struct OfSymbol<'r, 'a, 'x, S> {
    reader: &'r mut Reader<'a, S>,
    found: Sym,
    args: &'x [Node<'a, Expr>],
    at: (NodeRef, Ctx),
}

impl<S> OfSymbol<'_, '_, '_, S> {
    /// `made` of the arguments given to `of`, or the error of their count.
    fn given(
        &mut self,
        of: impl Into<Generic>,
        made: impl FnOnce(&mut Types, Vec<TyId>) -> TyId,
    ) -> TyId {
        let (node, ctx) = self.at;
        match self.reader.args(of, self.args, node, ctx) {
            Ok(args) => made(&mut self.reader.signed.typing.types, args),
            Err(error) => error,
        }
    }

    /// The type `form` makes of the arguments.
    fn read(&mut self, form: TypeForm) -> TyId {
        match form {
            TypeForm::Record(of) => {
                let (node, ctx) = self.at;
                self.reader.record(of, self.args, node, ctx)
            }
            TypeForm::Enum(of) => self.given(of, |types, args| types.enumerated(of, args)),
            TypeForm::Subset(subset) => {
                let symbols = self.reader.signed.names.symbols();
                let held = self.reader.signed.names.layouts().held(symbols, subset);
                let (of, only) = match held {
                    Ok((of, held)) => (of, held.to_vec()),
                    // None where the enum has no such subset, and the error
                    // where its own line did not read.
                    Err(Unlaid::Broken(why)) => return self.reader.signed.typing.types.error(why),
                    Err(Unlaid::Missing(of)) => (of, Vec::new()),
                };
                let all = symbols.variants(of).to_vec();
                self.given(of, |types, args| types.variants(of, args, only, &all))
            }
            TypeForm::Alias(alias) => {
                let target = self.reader.alias(alias);
                let params = self
                    .reader
                    .signed
                    .names
                    .symbols()
                    .under::<TypeParamId>(alias)
                    .to_vec();
                self.given(alias, |types, args| types.subst(target, &params, &args))
            }
            TypeForm::Unit(unit) => {
                let counted = (self.reader).count(self.found, self.args, &[0], self.at);
                match (counted, self.reader.measured(unit)) {
                    (Some(ty), _) | (None, Ok(ty)) => ty,
                    (None, Err(why)) => self.reader.signed.typing.types.error(why),
                }
            }
            TypeForm::Param(param) => {
                match (self.reader).count(self.found, self.args, &[0], self.at) {
                    Some(error) => error,
                    None => self.reader.signed.typing.types.param(param),
                }
            }
            TypeForm::Interface(of) => self.given(of, |types, args| types.interface(of, args)),
        }
    }
}

/// The type that provides an interface, at its own type parameters.
impl Reader<'_, Signing> {
    fn providing(&mut self, provider: Provider) -> TyId {
        match provider {
            Provider::Record(record) => {
                let args = self.own_params(record);
                self.signed.typing.types.record(record, args)
            }
            Provider::Enum(of) => {
                let args = self.own_params(of);
                self.signed.typing.types.enumerated(of, args)
            }
            Provider::Alias(alias) => self.alias(alias),
        }
    }
}

// What the stage that types expressions reads and states of signatures.
impl Reader<'_, Solving> {
    /// Says the declared value `of`, which signing left, is of the type
    /// `ty` its items solve.
    pub fn solve(&mut self, of: ValueId, ty: TyId) {
        self.signed.typing.sigs.state(of, ValueSig::Solved(ty));
    }
}

/// What a set's member or a map's key of the type `said`, which has no
/// equality, is refused with, wherever such a type is made.
pub(crate) fn unequal_key(said: &CitedText<Cited>) -> CitedText<Cited> {
    CitedText::new()
        .text("a set's member or a map's key is compared, and a ")
        .then(said)
        .text(
            " may be a value of an interface, which has no equality: use a list, or a map's value",
        )
}
