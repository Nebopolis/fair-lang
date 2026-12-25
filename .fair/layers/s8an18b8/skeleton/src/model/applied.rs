//! The attributes in effect on each node: its own, and those it inherits
//! from the nodes it stands in, each with where it is written. It is
//! built once from the elaborated attribute bodies, and a check reads it
//! through [`HasAttrs`].

use std::collections::{BTreeMap, BTreeSet};

use crate::HasTypes;
use crate::elaborated::{Elaborated, HasTerms};
use crate::form::{AttrSite, Valued};
use crate::model::StageGround;
use fair_core_ids::{LayerEntries, Layered, Owns};
use fair_lang_base::{Arena, Diagnosed, Id, Reported};
use fair_lang_derive::Layers;
use fair_names::language::NodeKind;
use fair_names::symbols::{FieldId, Group, Holder, OfHolder as _, RecordId, Sym};
use fair_terms::TermId;
use fair_value::{CheckerFault, NoValue, Value};

/// One attribute where it is written.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct WrittenAttr {
    /// Where it is written, which names the body that holds its values,
    /// and the node it stands on.
    pub site: AttrSite,
    /// Its record.
    pub record: RecordId,
    /// Each field it gives, with its value's term in the body.
    pub given: Box<[(FieldId, TermId)]>,
}

impl WrittenAttr {
    /// The term of the value it gives `field`, where it gives one.
    #[must_use]
    pub(crate) fn gives(&self, field: FieldId) -> Option<TermId> {
        todo!()
    }
}

/// The id of an attribute where it is written, among its layer's.
pub(super) type WrittenId = Id<WrittenAttr>;

/// How many attributes of one type a node may carry.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
enum Repeat {
    /// One.
    Once,
    /// Any number.
    Many,
}

/// What an attribute type's `via attr` says of it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct AttrVia {
    /// Where its `via attr` is written.
    pub(crate) mark: AttrSite,
    /// The kinds of node it may stand on.
    pub(crate) on: BTreeSet<NodeKind>,
    /// How many of it a node may carry.
    repeat: Repeat,
    /// The attribute types it may not share a node with.
    pub(crate) conflicts: BTreeSet<RecordId>,
    /// Whether it reaches the nodes under the node that carries it.
    pub(crate) reaches: bool,
}

/// One attribute type in effect on a node: every attribute of it that
/// reaches the node, nearest first. One of a type that is repeatable is
/// in effect alone.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Effect {
    /// The attribute type.
    pub record: RecordId,
    /// The attributes, the node's own first and then each it inherits.
    pub chain: Box<[WrittenId]>,
}

/// The attributes of std's nodes and of a design's: a design's layer over
/// std's, each where it is written, and the attribute types in effect on
/// each node with what each inherits.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub(crate) struct Applied(Layered<AppliedTable>);

/// The attributes of one layer's nodes.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct AppliedTable {
    written: Arena<WrittenAttr>,
    /// Each node's own attributes, in the order written.
    own: BTreeMap<Holder, Vec<WrittenId>>,
    /// What is in effect on each node that has anything in effect.
    effects: BTreeMap<Holder, Box<[Effect]>>,
    /// Each attribute type the layer's attributes name.
    types: BTreeMap<RecordId, AttrType>,
}

impl LayerEntries for AppliedTable {
    fn after(below: &AppliedTable) -> AppliedTable {
        todo!()
    }
}

impl Owns<WrittenId> for AppliedTable {
    fn holds(&self, id: WrittenId) -> bool {
        todo!()
    }
}

impl Applied {
    /// The attribute `id`, of the layer that holds it.
    ///
    /// # Panics
    /// `id` is of no layer under this one: it is of another design.
    #[must_use]
    pub(crate) fn get(&self, id: WrittenId) -> &WrittenAttr {
        todo!()
    }

    /// Every attribute of the own layer where it is written, in the order read.
    pub(crate) fn written(&self) -> impl Iterator<Item = (WrittenId, &WrittenAttr)> {
        todo!()
    }

    /// The attributes `node` carries itself, in the order written.
    #[must_use]
    pub(crate) fn own(&self, node: Holder) -> &[WrittenId] {
        todo!()
    }

    /// What is in effect on `node`.
    #[must_use]
    pub(crate) fn effects(&self, node: Holder) -> &[Effect] {
        todo!()
    }

    /// Every node of the own layer with something in effect, and what is.
    pub(crate) fn nodes(&self) -> impl Iterator<Item = (Holder, &[Effect])> {
        todo!()
    }

    /// Every node of std's layer and the design's that an attribute of
    /// `record` is in effect on.
    pub(crate) fn carrying(&self, record: RecordId) -> impl Iterator<Item = Holder> + '_ {
        todo!()
    }

    /// Whether an attribute of `record` is in effect on `node`.
    #[must_use]
    pub(crate) fn carries(&self, node: Holder, record: RecordId) -> bool {
        todo!()
    }

    /// What `record`, written after `via` in a layer, is.
    #[must_use]
    pub(crate) fn type_of(&self, record: RecordId) -> Option<&AttrType> {
        todo!()
    }

    /// Each record the own layer's attributes name, with what it is.
    pub(crate) fn types(&self) -> impl Iterator<Item = (RecordId, &AttrType)> {
        todo!()
    }

    /// The table of `typed`'s own nodes, over the one of what `base`
    /// stands on, std's for a design, whose attribute types a design's
    /// attributes may name.
    pub(crate) fn of(typed: &Elaborated, base: &StageGround) -> Applied {
        todo!()
    }

    /// What `record`'s own `via attr` says of it, of whichever layer
    /// declares it.
    fn describe(&self, typed: &Elaborated, record: RecordId) -> AttrType {
        todo!()
    }

    /// What is in effect on `node`: each attribute that reaches it, from
    /// itself or a node it stands in, whose type may stand on its kind.
    fn effects_on(&self, typed: &Elaborated, node: Holder) -> Vec<Effect> {
        todo!()
    }
}

impl Applied {
    /// Each attribute of the attribute type `record` in effect on `node`,
    /// where it is written, the nearest first: none where none is.
    pub(crate) fn chain(&self, node: Holder, record: RecordId) -> Vec<AttrSite> {
        todo!()
    }
}

/// A layer that has the attributes in effect on each of its nodes.
pub(crate) trait HasAttrs: HasTerms {
    /// The attributes of the layer's nodes.
    fn applied(&self) -> &Applied;
}

/// What a record written after `via` is: an attribute type its `via attr`
/// describes, no attribute type, or one whose `via attr` fails or does not
/// compute. A reader asks its facts.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum AttrType {
    /// An attribute type, as its `via attr` describes it.
    Described(AttrVia),
    /// A record that carries no `via attr`.
    NotAttr,
    /// An attribute type whose `via attr` holds this error, which is
    /// shown as itself.
    Failed(Reported),
    /// An attribute type whose `via attr`, written here, does not compute.
    Uncomputed(AttrSite),
    /// An attribute type whose `via attr`, written here, holds a known
    /// value in a form its declared type rules out: the checker's fault.
    Faulted(AttrSite, CheckerFault),
}

/// What is wrong with an attribute written, by what its type is (X10).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttrMisuse<'a> {
    /// Its record is no attribute type.
    NotAttr,
    /// It stands on a kind of node its type's `via attr` does not allow.
    Misplaced {
        /// The kinds of node it may stand on.
        allowed: &'a BTreeSet<NodeKind>,
    },
}

impl AttrType {
    /// How it is described, none otherwise.
    #[must_use]
    pub(crate) const fn described(&self) -> Option<&AttrVia> {
        todo!()
    }

    /// What is wrong with an attribute of it written on `on`: it is no
    /// attribute type, or its `via attr` does not allow the kind of node
    /// `on` is. None where its `via attr` holds an error, which is shown
    /// as itself, or does not compute, which is asked.
    #[must_use]
    pub(crate) fn misuse(&self, on: Holder) -> Option<AttrMisuse<'_>> {
        todo!()
    }

    /// Whether its `via attr` says it may not share a node with `record`;
    /// false where it describes none.
    #[must_use]
    pub(crate) fn conflicts_with(&self, record: RecordId) -> bool {
        todo!()
    }

    /// Where its `via attr` is written, with whether what it says
    /// computes or why not. None for a record of no attribute type or one
    /// whose `via attr` holds an error, which is shown as itself.
    #[must_use]
    pub(crate) fn via(&self) -> Option<(AttrSite, Result<(), NoValue>)> {
        todo!()
    }
}
