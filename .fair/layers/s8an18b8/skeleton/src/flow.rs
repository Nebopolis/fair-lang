//! A flow's line elaborated: its two ends as components, each item it
//! carries as the ops, events or records it names, and whether it
//! carries more. A flow is no symbol, so the line is kept by its node.

use fair_lang_base::{Arena, Diagnosed, Id, Reported, error_code};
use fair_lang_derive::Group;
use fair_names::layer::DeclaredFiles;
use fair_names::symbols::{
    ComponentId, EnumId, Group, Holder, LineAt, OpId, RecordId, SubsetId, Sym, VariantId,
};
use fair_syntax::{FlowDecl, InStore, Node, NodeId, NodeRef, Path};
use fair_types::codes::TypesCode;

use fair_types::read::Reader;

/// What a flow's line may name as what it carries: an item, or each
/// variant of an enum or of a subset.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
enum CarriesNamed {
    /// One item.
    Item(FlowItem),
    /// Each variant of an enum.
    Enum(EnumId),
    /// Each variant of a subset.
    Subset(SubsetId),
}

pub mod carried;
use carried::NoItem;

/// One item as a flow's line writes it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct LineItem {
    /// The node of its last name.
    pub at: NodeRef,
    /// Ops, events or a record it names. A subset or an enum is each of
    /// its variants.
    items: Box<[FlowItem]>,
}

impl LineItem {
    /// The items it stands for.
    #[must_use]
    pub(crate) fn items(&self) -> &[FlowItem] {
        todo!()
    }
}

/// Whether a flow carries only what its line states.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Extent {
    /// Its items and no more.
    Stated,
    /// `etc`: more than the design states.
    More,
}

/// The id of a flow's line among its layer's.
pub(crate) type FlowLineId = Id<FlowLine>;

/// One flow whose two ends are components. A flow whose end names no
/// component holds that names error at the end and is not here.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct FlowLine {
    /// Its line, which [`FlowLine::holder`] holds.
    pub at: NodeId<Id<FlowDecl>>,
    /// The component that calls or sends.
    pub from: ComponentId,
    /// The component that serves or receives.
    pub to: ComponentId,
    /// Each item as written. One whose name did not resolve holds that
    /// names error, and one no flow carries is a fault of `FlowLines`, and
    /// neither is here.
    pub items: Box<[LineItem]>,
    /// Whether it carries more than its items.
    pub(crate) extent: Extent,
}

impl FlowLine {
    /// The node its attributes stand on: its line.
    #[must_use]
    pub(crate) fn holder(&self) -> Holder {
        todo!()
    }

    /// Whether it carries `item` by what its line states.
    #[must_use]
    pub(crate) fn states(&self, item: FlowItem) -> bool {
        todo!()
    }

    /// Whether it may carry `item`: it states it, or carries more.
    #[must_use]
    pub(crate) fn may_carry(&self, item: FlowItem) -> bool {
        todo!()
    }
}

/// The flow lines of a layer's own files, in the order of the files and
/// their lines.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct FlowLines {
    lines: Arena<FlowLine>,
    /// Each item written on a line that no flow carries.
    faults: Vec<Reported>,
}

impl FlowLines {
    /// Each line with its id.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (FlowLineId, &FlowLine)> {
        todo!()
    }

    /// The line `id`.
    #[must_use]
    pub(crate) fn get(&self, id: FlowLineId) -> &FlowLine {
        todo!()
    }

    /// Reads each flow's line of the layer's own files through the names
    /// it resolves to, once `reader` has given every name of it its state.
    pub(crate) fn of(reader: &Reader<'_>) -> FlowLines {
        todo!()
    }
}

/// Reads each flow among the lines of a file.
struct ReadFlows<'r, 'a> {
    reader: &'r Reader<'a>,
    lines: &'r mut Arena<FlowLine>,
    faults: &'r mut Vec<Reported>,
}

impl ReadFlows<'_, '_> {
    fn flow(&mut self, decl: Node<'_, FlowDecl>) {
        todo!()
    }
}

/// What a flow item that names `is` carries, or why it carries nothing.
fn carries(layer: &DeclaredFiles, is: Sym) -> Result<Box<[FlowItem]>, NoItem> {
    todo!()
}

/// What a flow item or a sent value is: an op, an event or a record.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Group)]
pub enum FlowItem {
    /// An op, which the receiver serves.
    Op(OpId),
    /// A variant of an event enum, which a machine of the receiver takes.
    Event(VariantId),
    /// A record, carried as data.
    Data(RecordId),
}

impl FlowItem {
    /// The event, none for an op or data.
    #[must_use]
    pub(crate) const fn as_event(self) -> Option<VariantId> {
        todo!()
    }
}
