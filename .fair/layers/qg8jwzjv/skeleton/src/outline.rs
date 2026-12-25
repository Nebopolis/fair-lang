//! The outline of a file: the nodes a person names, edits and keys. They
//! are the forms with an arena of their own the outline holds, and the
//! case lines of a function or a transition. Each has its own line, the
//! lines it owns after that line, its parts, and the nodes under it.

use fair_base::{Is, Name};
use fair_lang_base::{Id, Span};

use crate::expression::{Expr, ExprRule, ValueExpr, ValueHole, Valued};
use crate::file::File;
use crate::forms::seal::Named;
use crate::forms::{
    AnswerDecl, Attr, AttrRule, BodyLine, BoundExpr, BoundTo, Branch, ComponentChild,
    ComponentLine, ConstDecl, EffectDecl, EnumChild, EnumDecl, EnumLine, FieldRule, FnDecl,
    InterfaceChild, InterfaceLine, MachineChild, MachineLine, MethodBound, MethodBoundIs,
    MethodDecl, PartIs, PartLine, ProvidesChild, ProvidesDecl, ProvidesLine, RecordDecl,
    RecordSlot, RuleDecl, SlotLine, Stated, Top, TopForm, TopLine, TypeChild, TypeLine,
    VariantRule,
};
use crate::handle::{InStore, Node};
use crate::kind::PartKind;
use crate::member::Member;
use crate::pattern::{Case, Pat, PatRule};
use crate::store::{NodeRef, Outlined, Slot, Store};
use crate::tree::{ForkOver, Forks, Grows, Holds, Line, ListOver, NodeId, Origin, Over};
use crate::{Entry as _, Printer, Write};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Is)]
#[is(on = Spot)]
pub(crate) enum Spotted {
    /// A form the outline holds, which has an arena of its own.
    #[is(built(from))]
    Node(Outlined),
    /// A case line of a function or a transition.
    Case(CaseSpot),
    /// A `via` line of the file's folder.
    Via(ViaSpot),
}

/// A node of the outline: a form with an arena of its own, a case line by
/// the node it is under and its place among them, or a `via` line.
#[derive(Clone, Copy, PartialOrd, Ord, Hash, Debug)]
pub struct Spot(pub(crate) Spotted);

/// A case line of a function or a transition, by the node it is under and
/// its place among them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct CaseSpot {
    /// The node it is under.
    pub(crate) of: Outlined,
    /// Its place among the case lines.
    pub(crate) at: usize,
}

/// A `via` line of the file's folder, by its place among the file's lines,
/// which a reader keys where it declares a deliverable.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct ViaSpot(pub(crate) usize);

impl NodeRef {
    /// The node as the outline spots it, where the outline holds nodes of
    /// its kind.
    #[must_use]
    pub fn outline(self) -> Option<NodeId<Spot>> {
        todo!()
    }
}

impl NodeId<Spot> {
    /// The node with an arena of its own that this outline spot stands for,
    /// where it is one.
    #[must_use]
    pub fn node(self) -> Option<NodeRef> {
        todo!()
    }
}

impl Spot {
    /// The node, where it is one.
    #[must_use]
    pub(crate) fn node(self) -> Option<Outlined> {
        todo!()
    }

    /// The case line `at` under `of`.
    const fn case(of: Outlined, at: usize) -> Spot {
        todo!()
    }

    /// The `via` line at `at` among the file's lines.
    const fn via(at: usize) -> Spot {
        todo!()
    }

    /// Its kind, as the ids table spells it.
    #[must_use]
    pub const fn kind(self) -> PartKind {
        todo!()
    }
}

/// A line as the outline reads it: where it was read, the comment that
/// ends it, and whether it is marked `pub`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OwnLine {
    at: Origin,
    comment: Option<Origin>,
    exported: bool,
}

impl OwnLine {
    fn of<T>(line: &Line<T>) -> OwnLine {
        todo!()
    }

    /// Where the line was read from, its comment included.
    #[must_use]
    pub const fn origin(self) -> Origin {
        todo!()
    }

    /// Whether the line is marked `pub`.
    #[must_use]
    pub const fn exported(self) -> bool {
        todo!()
    }

    /// The bytes of the line without the comment that ends it, where it
    /// was read.
    #[must_use]
    pub fn bare(self) -> Option<Span> {
        todo!()
    }
}

/// What a hole a node binds says: how it is chosen and whether it names
/// an `interim`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HoleWritten {
    among: bool,
    interim: bool,
}

impl HoleWritten {
    /// Whether this hole chooses among a set or type and lacks an `interim`.
    #[must_use]
    pub const fn owes_interim(self) -> bool {
        todo!()
    }
}

/// What a node of the outline holds after its own line.
pub struct Outline<'f> {
    own: Vec<OwnLine>,
    parts: Vec<&'f PartLine>,
    under: Vec<(Spot, OwnLine)>,
}

impl<'f> Outline<'f> {
    const fn new() -> Outline<'f> {
        todo!()
    }

    /// The lines it owns, in order: its parts, its items written on lines
    /// of their own, and the lines under it that did not read.
    #[must_use]
    pub fn own(&self) -> &[OwnLine] {
        todo!()
    }

    /// The nodes under it, each with its own line, in order.
    #[must_use]
    pub fn under(&self) -> &[(Spot, OwnLine)] {
        todo!()
    }

    fn node(&mut self, node: impl Into<Outlined>, line: OwnLine) {
        todo!()
    }

    fn part(&mut self, part: &'f PartLine, line: OwnLine) {
        todo!()
    }
}

/// The values a node binds after `=`, read through the store's `$nodes`
/// and each arena's `$get`, as references that are `$mut` or not.
macro_rules! bound {
    ($store:expr, $slot:expr, $holds:ident, $nodes:ident, $get:ident, $($mut:ident)?) => {{
        let mut out = Vec::new();
        let slot: Slot = $slot;
        if let Some(id) = slot.of::<ConstDecl>() {
            {
                let node = $holds::<ConstDecl>::$nodes($store).$get(id);
                if let Ok(head) = & $($mut)? node.head
                    && let BoundExpr::Is(value) = & $($mut)? head.is.0
                {
                    out.push(value);
                }
            }
        } else if let Some(id) = slot.of::<FnDecl>() {
            {
                let node = $holds::<FnDecl>::$nodes($store).$get(id);
                if let Forks::Line(_, Some(BoundTo(BoundExpr::Is(value)))) = & $($mut)? node.head.0 {
                    out.push(value);
                }
            }
        } else if let Some(id) = slot.of::<MethodDecl>() {
            {
                let node = $holds::<MethodDecl>::$nodes($store).$get(id);
                if let Forks::Line(_, Some(MethodBound(MethodBoundIs::Is(value)))) =
                    & $($mut)? node.head.0
                {
                    out.push(value);
                }
            }
        } else if let Some(id) = slot.of::<RecordDecl>() {
            {
                let node = $holds::<RecordDecl>::$nodes($store).$get(id);
                if let Ok(head) = & $($mut)? node.head {
                    for slot in & $($mut)? head.slots.slots {
                        if let RecordSlot(SlotLine::Field(field)) = & $($mut)? slot.is
                            && let Some(value) = & $($mut)? field.default
                        {
                            out.push(value);
                        }
                    }
                }
            }
        }
        out
    }};
}

impl File {
    /// The nodes of the outline that stand under no other, each with its
    /// own line, in order: a `via` line of the folder among them.
    #[must_use]
    pub fn tops(&self) -> Vec<(Spot, OwnLine)> {
        todo!()
    }

    /// What the node `spot` holds after its own line.
    #[must_use]
    pub fn outline(&self, spot: Spot) -> Outline<'_> {
        todo!()
    }

    /// Each form of type `D` the file holds, in the order read: the
    /// flows, holds and accepts, and the declarations of one form.
    pub fn each<D: TopForm + 'static>(&self) -> impl Iterator<Item = Node<'_, D>> + '_ {
        todo!()
    }

    /// The name the node `spot` declares. A head that did not read gives
    /// the name it read before its error.
    #[must_use]
    pub fn declares(&self, spot: Spot) -> Option<Node<'_, Name>> {
        todo!()
    }

    /// The path step the node `spot` takes under its parent: its declared name,
    /// the interface name of a `provides` block, or the op name of an answer.
    #[must_use]
    pub fn path_step(&self, spot: Spot) -> Option<&Name> {
        todo!()
    }

    /// The name written at `slot` of this file, where a name or a member
    /// stands there.
    #[must_use]
    pub fn name_at(&self, slot: Slot) -> Option<&Name> {
        todo!()
    }

    /// The node of every name and every member the file writes: the names
    /// first, then the members, each in the order read.
    pub fn name_slots(&self) -> impl Iterator<Item = Slot> + '_ {
        todo!()
    }

    /// The first hole the node `spot` binds after `=`: a const's value, the
    /// value on a function's line, or the default of one of a record's
    /// fields.
    #[must_use]
    pub fn hole(&self, spot: Spot) -> Option<HoleWritten> {
        todo!()
    }

    /// Whether the node at `spot` is a rule graded `must`.
    #[must_use]
    pub fn is_must(&self, spot: Spot) -> bool {
        todo!()
    }

    /// Whether the node at `spot` is unstated: an effect with no frame or
    /// calls, or a function with no definition.
    #[must_use]
    pub fn in_prose(&self, spot: Spot) -> bool {
        todo!()
    }

    /// The lines of the folder's own, the parts that stand under no node,
    /// in order.
    #[must_use]
    pub fn folder_lines(&self) -> Vec<OwnLine> {
        todo!()
    }

    /// The bytes the node `spot`, whose own line is `line`, is written
    /// over: its lines and the nodes under it, where it was read.
    #[must_use]
    pub fn extent(&self, spot: Spot, line: OwnLine) -> Option<Span> {
        todo!()
    }

    /// The spot of the folder's `via` line whose record's name ends at the
    /// node `record`, as [`File::tops`] numbers the lines.
    #[must_use]
    pub fn via_of(&self, record: Slot) -> Option<Spot> {
        todo!()
    }

    /// The `via` part, of a node or of the folder, whose record's name ends
    /// at the node `record`, as the language writes it.
    #[must_use]
    pub fn attribute(&self, record: Slot) -> Option<String> {
        todo!()
    }

    /// The expression at `node` as the language writes it, where `node` is
    /// an expression of this file.
    #[must_use]
    pub fn expression(&self, node: NodeRef) -> Option<String> {
        todo!()
    }

    /// The pattern at `node` as the language writes it, where `node` is a
    /// pattern of this file.
    #[must_use]
    pub fn pattern(&self, node: NodeRef) -> Option<String> {
        todo!()
    }

    /// The fields of the record or the variants of the enum at `slot`, in
    /// the order written, each with its name's slot, its name and its text
    /// as the language writes it. Any other form has none.
    #[must_use]
    pub fn members(&self, slot: Slot) -> Vec<(Slot, Name, String)> {
        todo!()
    }

    /// `value` as the language writes it by the shape `shape`.
    fn printed<W: Write<Store>>(&self, shape: &W, value: &W::Out) -> Option<String> {
        todo!()
    }
}

/// The values the node `slot` binds after `=`, to change them.
pub(crate) fn values_mut(store: &mut Store, slot: Slot) -> Vec<&mut ValueExpr> {
    todo!()
}

/// A form the outline holds, whichever shape of block it is.
pub(crate) trait Outlines {
    /// The name it declares.
    fn name(&self, store: &Store) -> Option<Id<Name>>;
    /// What it holds after its own line, as the node `of`.
    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>);
    /// What its case line `at` holds after that line.
    fn case<'f>(&'f self, at: usize, out: &mut Outline<'f>);
}

/// What a line under a node is to it: a node of the outline, or a line of
/// its own.
trait Child {
    /// Puts this, read from `line`, into `out`: `of` is the node it is
    /// under and `at` its place among the lines of its kind.
    fn place<'f>(&'f self, line: OwnLine, of: Outlined, at: usize, out: &mut Outline<'f>);

    /// What it holds after its line, where it is a case.
    fn case<'f>(&'f self, _: &mut Outline<'f>) {
        todo!()
    }
}

fn place<'f, C: Child + 'f>(
    lines: impl IntoIterator<Item = &'f Line<C>>,
    of: Outlined,
    out: &mut Outline<'f>,
) {
    todo!()
}

impl Child for PartLine {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for EnumChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for TypeChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for ProvidesChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for BodyLine {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for MachineChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for InterfaceChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for ComponentChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for Case {
    fn place<'f>(&'f self, line: OwnLine, of: Outlined, at: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl Child for Over<Branch, PartLine> {
    fn place<'f>(&'f self, line: OwnLine, of: Outlined, at: usize, out: &mut Outline<'f>) {
        todo!()
    }

    fn case<'f>(&'f self, out: &mut Outline<'f>) {
        todo!()
    }
}

impl<H, C: Child> Outlines for Over<H, C>
where
    Over<H, C>: Named,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        todo!()
    }

    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>) {
        todo!()
    }

    fn case<'f>(&'f self, _: usize, _: &mut Outline<'f>) {
        todo!()
    }
}

impl<H, A, C: Child, R: Child> Outlines for ForkOver<H, A, C, R>
where
    ForkOver<H, A, C, R>: Named,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        todo!()
    }

    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>) {
        todo!()
    }

    fn case<'f>(&'f self, at: usize, out: &mut Outline<'f>) {
        todo!()
    }
}

impl<H, I, R: Child> Outlines for ListOver<H, I, R>
where
    ListOver<H, I, R>: Named,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        todo!()
    }

    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>) {
        todo!()
    }

    fn case<'f>(&'f self, _: usize, _: &mut Outline<'f>) {
        todo!()
    }
}
