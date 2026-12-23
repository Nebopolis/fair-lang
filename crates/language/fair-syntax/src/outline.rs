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
        let slot = Spot::from(Outlined::of(self.slot)?);
        Some(NodeId {
            file: self.file,
            slot,
        })
    }
}

impl NodeId<Spot> {
    /// The node with an arena of its own that this outline spot stands for,
    /// where it is one.
    #[must_use]
    pub fn node(self) -> Option<NodeRef> {
        Some(NodeId {
            file: self.file,
            slot: Slot::from(self.slot.node()?),
        })
    }
}

impl Spot {
    /// The node, where it is one.
    #[must_use]
    pub(crate) fn node(self) -> Option<Outlined> {
        if let Spotted::Node(node) = self.0 {
            Some(node)
        } else {
            None
        }
    }

    /// The case line `at` under `of`.
    const fn case(of: Outlined, at: usize) -> Spot {
        Spot(Spotted::Case(CaseSpot { of, at }))
    }

    /// The `via` line at `at` among the file's lines.
    const fn via(at: usize) -> Spot {
        Spot(Spotted::Via(ViaSpot(at)))
    }

    /// Its kind, as the ids table spells it.
    #[must_use]
    pub const fn kind(self) -> PartKind {
        match self.0 {
            Spotted::Node(node) => PartKind::of_arena(node.0),
            Spotted::Case(_) => PartKind::Case,
            Spotted::Via(_) => PartKind::Via,
        }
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
        OwnLine {
            at: line.origin(),
            comment: line.comment().map(crate::Comment::origin),
            exported: false,
        }
    }

    /// Where the line was read from, its comment included.
    #[must_use]
    pub const fn origin(self) -> Origin {
        self.at
    }

    /// Whether the line is marked `pub`.
    #[must_use]
    pub const fn exported(self) -> bool {
        self.exported
    }

    /// The bytes of the line without the comment that ends it, where it
    /// was read.
    #[must_use]
    pub fn bare(self) -> Option<Span> {
        let at = self.at.span()?;
        let comment = self.comment.and_then(Origin::span);
        let end = comment.map_or(at.end(), |comment| {
            comment.start().clamp(at.start(), at.end())
        });
        Some(Span::between(at.file(), at.start(), end))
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
        self.among && !self.interim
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
        Outline {
            own: Vec::new(),
            parts: Vec::new(),
            under: Vec::new(),
        }
    }

    /// The lines it owns, in order: its parts, its items written on lines
    /// of their own, and the lines under it that did not read.
    #[must_use]
    pub fn own(&self) -> &[OwnLine] {
        &self.own
    }

    /// The nodes under it, each with its own line, in order.
    #[must_use]
    pub fn under(&self) -> &[(Spot, OwnLine)] {
        &self.under
    }

    fn node(&mut self, node: impl Into<Outlined>, line: OwnLine) {
        self.under.push((Spot::from(node.into()), line));
    }

    fn part(&mut self, part: &'f PartLine, line: OwnLine) {
        self.parts.push(part);
        self.own.push(line);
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
        let mut out = Outline::new();
        for (at, line) in self.tree().lines().iter().enumerate() {
            let own = OwnLine::of(line);
            match line.is() {
                Ok(Top(TopLine::Decl(marked))) => {
                    let own = OwnLine {
                        exported: marked.vis.is_some(),
                        ..own
                    };
                    out.node(marked.decl.node(), own);
                }
                Ok(Top(TopLine::Part(PartLine(PartIs::Via(_))))) => {
                    out.under.push((Spot::via(at), own));
                }
                Ok(top) => {
                    if let Some(node) = top.slot().and_then(Outlined::of) {
                        out.node(node, own);
                    }
                }
                Err(_) => {}
            }
        }
        out.under
    }

    /// What the node `spot` holds after its own line.
    #[must_use]
    pub fn outline(&self, spot: Spot) -> Outline<'_> {
        let store = self.tree().store();
        let mut out = Outline::new();
        match spot.0 {
            Spotted::Node(at) => store.outlined(at).lines(at, &mut out),
            Spotted::Case(CaseSpot { of, at }) => store.outlined(of).case(at, &mut out),
            // A folder's `via` line holds nothing after its own line.
            Spotted::Via(_) => {}
        }
        out
    }

    /// Each form of type `D` the file holds, in the order read: the
    /// flows, holds and accepts, and the declarations of one form.
    pub fn each<D: TopForm + 'static>(&self) -> impl Iterator<Item = Node<'_, D>> + '_ {
        let tree = self.handles();
        self.tree()
            .store()
            .each::<D>()
            .map(move |(id, _)| tree.node(id))
    }

    /// The name the node `spot` declares. A head that did not read gives
    /// the name it read before its error.
    #[must_use]
    pub fn declares(&self, spot: Spot) -> Option<Node<'_, Name>> {
        let at = spot.node()?;
        let store = self.tree().store();
        let name = store.outlined(at).name(store)?;
        Some(self.handles().node(name))
    }

    /// The path step the node `spot` takes under its parent: its declared name,
    /// the interface name of a `provides` block, or the op name of an answer.
    #[must_use]
    pub fn path_step(&self, spot: Spot) -> Option<&Name> {
        if let Some(name) = self.declares(spot) {
            return Some(name.name());
        }
        let at = Slot::from(spot.node()?);
        if let Some(id) = at.of::<ProvidesDecl>() {
            let head = self.handles().node(id).head().ok()?;
            return head.of().type_head().0.path()?.last().map(|(_, name)| name);
        }
        if let Some(id) = at.of::<AnswerDecl>() {
            let head = self.handles().node(id).head().ok()?;
            return Some(head.op().name());
        }
        None
    }

    /// The name written at `slot` of this file, where a name or a member
    /// stands there.
    #[must_use]
    pub fn name_at(&self, slot: Slot) -> Option<&Name> {
        self.tree().store().name(slot)
    }

    /// The node of every name and every member the file writes: the names
    /// first, then the members, each in the order read.
    pub fn name_slots(&self) -> impl Iterator<Item = Slot> + '_ {
        let store = self.tree().store();
        let names = store.each::<Name>().map(|(id, _)| Slot::from(id));
        names.chain(store.each::<Member>().map(|(id, _)| Slot::from(id)))
    }

    /// The first hole the node `spot` binds after `=`: a const's value, the
    /// value on a function's line, or the default of one of a record's
    /// fields.
    #[must_use]
    pub fn hole(&self, spot: Spot) -> Option<HoleWritten> {
        let at = spot.node()?;
        let values = bound!(self.tree().store(), Slot::from(at), Holds, nodes, get,);
        values.into_iter().find_map(|value| match &value.0 {
            Valued::Hole(hole) => {
                let hole: InStore<'_, ValueHole> = self.handles().part(hole);
                Some(HoleWritten {
                    among: hole.chooses_among(),
                    interim: hole.has_interim(),
                })
            }
            Valued::Expr(_) => None,
        })
    }

    /// Whether the node at `spot` is a rule graded `must`.
    #[must_use]
    pub fn is_must(&self, spot: Spot) -> bool {
        let rule = spot.node().and_then(|at| Slot::from(at).of::<RuleDecl>());
        let head = rule.and_then(|id| self.tree().store().get(id).head.as_ref().ok());
        head.is_some_and(|head| head.grade.is_must())
    }

    /// Whether the node at `spot` is unstated: an effect with no frame or
    /// calls, or a function with no definition.
    #[must_use]
    pub fn in_prose(&self, spot: Spot) -> bool {
        let Some(at) = spot.node().map(Slot::from) else {
            return false;
        };
        let store = self.tree().store();
        if let Some(id) = at.of::<EffectDecl>() {
            let head = store.get(id).head.as_ref().ok();
            head.is_some_and(|head| {
                head.reads.is_none() && head.writes.is_none() && head.calls.is_none()
            })
        } else if let Some(id) = at.of::<FnDecl>() {
            store.get(id).in_prose()
        } else if let Some(id) = at.of::<MethodDecl>() {
            store.get(id).in_prose()
        } else {
            false
        }
    }

    /// The lines of the folder's own, the parts that stand under no node,
    /// in order.
    #[must_use]
    pub fn folder_lines(&self) -> Vec<OwnLine> {
        let lines = self.tree().lines().iter();
        let parts = lines.filter(|line| matches!(line.is(), Ok(Top(TopLine::Part(_)))));
        parts.map(OwnLine::of).collect()
    }

    /// The bytes the node `spot`, whose own line is `line`, is written
    /// over: its lines and the nodes under it, where it was read.
    #[must_use]
    pub fn extent(&self, spot: Spot, line: OwnLine) -> Option<Span> {
        let head = line.at.span()?;
        let outline = self.outline(spot);
        let own = outline.own.iter().filter_map(|line| line.at.span());
        let under = (outline.under.iter()).filter_map(|(spot, line)| self.extent(*spot, *line));
        let end = own.chain(under).map(Span::end).fold(head.end(), u32::max);
        Some(Span::between(head.file(), head.start(), end))
    }

    /// The spot of the folder's `via` line whose record's name ends at the
    /// node `record`, as [`File::tops`] numbers the lines.
    #[must_use]
    pub fn via_of(&self, record: Slot) -> Option<Spot> {
        let lines = self.tree().lines().iter().enumerate();
        let (at, _) = lines.into_iter().find(|(_, line)| match line.is() {
            Ok(Top(TopLine::Part(PartLine(PartIs::Via(via))))) => via.head.last() == record,
            Ok(Top(
                TopLine::Part(PartLine(PartIs::Given(_)))
                | TopLine::Use(_)
                | TopLine::Flow(_)
                | TopLine::Decl(_),
            ))
            | Err(_) => false,
        })?;
        Some(Spot::via(at))
    }

    /// The `via` part, of a node or of the folder, whose record's name ends
    /// at the node `record`, as the language writes it.
    #[must_use]
    pub fn attribute(&self, record: Slot) -> Option<String> {
        let mut spots: Vec<Spot> = self.tops().into_iter().map(|(spot, _)| spot).collect();
        while let Some(spot) = spots.pop() {
            let vias: Vec<&Attr> = match spot.0 {
                Spotted::Via(ViaSpot(at)) => match self.tree().lines().get(at).map(Line::is) {
                    Some(Ok(Top(TopLine::Part(PartLine(PartIs::Via(via)))))) => vec![via],
                    Some(
                        Ok(Top(
                            TopLine::Part(PartLine(PartIs::Given(_)))
                            | TopLine::Use(_)
                            | TopLine::Flow(_)
                            | TopLine::Decl(_),
                        ))
                        | Err(_),
                    )
                    | None => Vec::new(),
                },
                Spotted::Node(_) | Spotted::Case(_) => {
                    let outline = self.outline(spot);
                    spots.extend(outline.under().iter().map(|(under, _)| *under));
                    (outline.parts.iter())
                        .filter_map(|part| match &part.0 {
                            PartIs::Via(via) => Some(via),
                            PartIs::Given(_) => None,
                        })
                        .collect()
                }
            };
            if let Some(via) = vias.into_iter().find(|via| via.head.last() == record) {
                return self.printed(&AttrRule::shape(), via);
            }
        }
        None
    }

    /// The expression at `node` as the language writes it, where `node` is
    /// an expression of this file.
    #[must_use]
    pub fn expression(&self, node: NodeRef) -> Option<String> {
        let expr = node
            .slot
            .of::<Expr>()
            .filter(|_| node.file == self.tree().file())?;
        self.printed(&ExprRule::shape(), &expr)
    }

    /// The pattern at `node` as the language writes it, where `node` is a
    /// pattern of this file.
    #[must_use]
    pub fn pattern(&self, node: NodeRef) -> Option<String> {
        let pat = node
            .slot
            .of::<Pat>()
            .filter(|_| node.file == self.tree().file())?;
        self.printed(&PatRule::shape(), &pat)
    }

    /// The fields of the record or the variants of the enum at `slot`, in
    /// the order written, each with its name's slot, its name and its text
    /// as the language writes it. Any other form has none.
    #[must_use]
    pub fn members(&self, slot: Slot) -> Vec<(Slot, Name, String)> {
        let store = self.tree().store();
        if let Some(id) = slot.of::<RecordDecl>() {
            let Ok(head) = &store.get(id).head else {
                return Vec::new();
            };
            return (head.slots.fields())
                .filter_map(|field| {
                    let text = self.printed(&FieldRule::shape(), field)?;
                    let name = store.get(field.name).name().clone();
                    Some((Slot::from(field.name), name, text))
                })
                .collect();
        }
        if let Some(id) = slot.of::<EnumDecl>() {
            return (store.get(id).variants())
                .filter_map(|variant| {
                    let text = self.printed(&VariantRule::shape(), variant)?;
                    let name = store.get(variant.name).clone();
                    Some((Slot::from(variant.name), name, text))
                })
                .collect();
        }
        Vec::new()
    }

    /// `value` as the language writes it by the shape `shape`.
    fn printed<W: Write<Store>>(&self, shape: &W, value: &W::Out) -> Option<String> {
        let mut out = Printer::new(self.tree().store(), self.tree().file());
        out.one(shape, value);
        let text = out.finish(&[]).ok()?;
        Some(text.trim().to_owned())
    }
}

/// The values the node `slot` binds after `=`, to change them.
pub(crate) fn values_mut(store: &mut Store, slot: Slot) -> Vec<&mut ValueExpr> {
    bound!(store, slot, Grows, nodes_mut, get_mut, mut)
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
    fn case<'f>(&'f self, _: &mut Outline<'f>) {}
}

fn place<'f, C: Child + 'f>(
    lines: impl IntoIterator<Item = &'f Line<C>>,
    of: Outlined,
    out: &mut Outline<'f>,
) {
    for (at, line) in lines.into_iter().enumerate() {
        match line.is() {
            Ok(child) => child.place(OwnLine::of(line), of, at, out),
            Err(_) => out.own.push(OwnLine::of(line)),
        }
    }
}

impl Child for PartLine {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        out.part(self, line);
    }
}

impl Child for EnumChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            EnumLine::Provides(id) => out.node(*id, line),
            EnumLine::Method(marked) => {
                let line = OwnLine {
                    exported: marked.vis.is_some(),
                    ..line
                };
                out.node(marked.decl, line);
            }
            EnumLine::Subset(_) | EnumLine::Part(_) => out.own.push(line),
        }
    }
}

impl Child for TypeChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            TypeLine::Provides(id) => out.node(*id, line),
            TypeLine::Method(marked) => {
                let line = OwnLine {
                    exported: marked.vis.is_some(),
                    ..line
                };
                out.node(marked.decl, line);
            }
            TypeLine::Part(part) => out.part(part, line),
        }
    }
}

impl Child for ProvidesChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            ProvidesLine::Answer(id) => out.node(*id, line),
            ProvidesLine::Part(part) => out.part(part, line),
        }
    }
}

impl Child for BodyLine {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            Stated::Rule(id) => out.node(*id, line),
            Stated::Part(part) => out.part(part, line),
        }
    }
}

impl Child for MachineChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            MachineLine::Transition(id) => out.node(*id, line),
            MachineLine::Rule(id) => out.node(*id, line),
            MachineLine::Part(part) => out.part(part, line),
        }
    }
}

impl Child for InterfaceChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            InterfaceLine::Op(id) => out.node(*id, line),
            InterfaceLine::Include(_) => out.own.push(line),
            InterfaceLine::Part(part) => out.part(part, line),
        }
    }
}

impl Child for ComponentChild {
    fn place<'f>(&'f self, line: OwnLine, _: Outlined, _: usize, out: &mut Outline<'f>) {
        match &self.0 {
            ComponentLine::Owned(owned) => {
                let line = OwnLine {
                    exported: owned.vis.is_some(),
                    ..line
                };
                out.node(owned.decl.node(), line);
            }
            ComponentLine::Part(part) => out.part(part, line),
        }
    }
}

impl Child for Case {
    fn place<'f>(&'f self, line: OwnLine, of: Outlined, at: usize, out: &mut Outline<'f>) {
        out.under.push((Spot::case(of, at), line));
    }
}

impl Child for Over<Branch, PartLine> {
    fn place<'f>(&'f self, line: OwnLine, of: Outlined, at: usize, out: &mut Outline<'f>) {
        out.under.push((Spot::case(of, at), line));
    }

    fn case<'f>(&'f self, out: &mut Outline<'f>) {
        out.own.extend(self.under.iter().map(OwnLine::of));
    }
}

impl<H, C: Child> Outlines for Over<H, C>
where
    Over<H, C>: Named,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        Named::name(self, store)
    }

    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>) {
        place(&self.under, of, out);
    }

    fn case<'f>(&'f self, _: usize, _: &mut Outline<'f>) {}
}

impl<H, A, C: Child, R: Child> Outlines for ForkOver<H, A, C, R>
where
    ForkOver<H, A, C, R>: Named,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        Named::name(self, store)
    }

    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>) {
        place(self.head.cases(), of, out);
        place(&self.under, of, out);
    }

    fn case<'f>(&'f self, at: usize, out: &mut Outline<'f>) {
        let case = self.head.cases().nth(at).and_then(|line| line.is().ok());
        if let Some(case) = case {
            case.case(out);
        }
    }
}

impl<H, I, R: Child> Outlines for ListOver<H, I, R>
where
    ListOver<H, I, R>: Named,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        Named::name(self, store)
    }

    fn lines<'f>(&'f self, of: Outlined, out: &mut Outline<'f>) {
        out.own.extend(self.head.lines().map(OwnLine::of));
        place(&self.under, of, out);
    }

    fn case<'f>(&'f self, _: usize, _: &mut Outline<'f>) {}
}
