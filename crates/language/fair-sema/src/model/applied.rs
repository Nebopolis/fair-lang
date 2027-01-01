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
use fair_names::symbols::{FieldId, Group, Holder, LineAt, OfHolder as _, RecordId, Sym};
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
        let given = self.given.iter().find(|(of, _)| *of == field);
        given.map(|(_, term)| *term)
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
        AppliedTable {
            written: Arena::after(below.written.next()),
            ..AppliedTable::default()
        }
    }
}

impl Owns<WrittenId> for AppliedTable {
    fn holds(&self, id: WrittenId) -> bool {
        self.written.holds(id)
    }
}

impl Applied {
    /// The attribute `id`, of the layer that holds it.
    ///
    /// # Panics
    /// `id` is of no layer under this one: it is of another design.
    #[must_use]
    pub(crate) fn get(&self, id: WrittenId) -> &WrittenAttr {
        self.0.holding(id).written.get(id)
    }

    /// Every attribute of the own layer where it is written, in the order read.
    pub(crate) fn written(&self) -> impl Iterator<Item = (WrittenId, &WrittenAttr)> {
        let written = &self.0.own().written;
        written.ids().map(|id| (id, written.get(id)))
    }

    /// The attributes `node` carries itself, in the order written.
    #[must_use]
    pub(crate) fn own(&self, node: Holder) -> &[WrittenId] {
        self.0
            .layers()
            .find_map(|layer| layer.own.get(&node))
            .map_or(&[], Vec::as_slice)
    }

    /// What is in effect on `node`.
    #[must_use]
    pub(crate) fn effects(&self, node: Holder) -> &[Effect] {
        self.0
            .layers()
            .find_map(|layer| layer.effects.get(&node))
            .map_or(&[], |effects| effects)
    }

    /// Every node of the own layer with something in effect, and what is.
    pub(crate) fn nodes(&self) -> impl Iterator<Item = (Holder, &[Effect])> {
        let effects = &self.0.own().effects;
        effects.iter().map(|(node, effects)| (*node, &**effects))
    }

    /// Every node of std's layer and the design's that an attribute of
    /// `record` is in effect on.
    pub(crate) fn carrying(&self, record: RecordId) -> impl Iterator<Item = Holder> + '_ {
        let each = self.0.layers().flat_map(|layer| layer.effects.iter());
        each.filter(move |(_, effects)| effects.iter().any(|effect| effect.record == record))
            .map(|(node, _)| *node)
    }

    /// Whether an attribute of `record` is in effect on `node`.
    #[must_use]
    pub(crate) fn carries(&self, node: Holder, record: RecordId) -> bool {
        self.effects(node)
            .iter()
            .any(|effect| effect.record == record)
    }

    /// What `record`, written after `via` in a layer, is.
    #[must_use]
    pub(crate) fn type_of(&self, record: RecordId) -> Option<&AttrType> {
        self.0.layers().find_map(|layer| layer.types.get(&record))
    }

    /// Each record the own layer's attributes name, with what it is.
    pub(crate) fn types(&self) -> impl Iterator<Item = (RecordId, &AttrType)> {
        let types = &self.0.own().types;
        types.iter().map(|(record, ty)| (*record, ty))
    }

    /// The table of `typed`'s own nodes, over the one of what `base`
    /// stands on, std's for a design, whose attribute types a design's
    /// attributes may name.
    pub(crate) fn of(typed: &Elaborated, base: &StageGround) -> Applied {
        let mut applied = Applied::start(base, |std| std.applied());
        for (site, viewed) in typed.bodies().each::<AttrSite>() {
            let Some(of) = viewed.parts().of() else {
                continue;
            };
            let own = applied.0.own_mut();
            let id = own.written.alloc(WrittenAttr {
                site,
                record: of.record,
                given: of.given.clone(),
            });
            own.own.entry(site.on).or_default().push(id);
        }
        let mark = typed.vocab().attr.record;
        // Each record a `via attr` of the layer marks is an attribute type, named or not.
        let marked = (applied.written())
            .filter(|(_, w)| w.record == mark)
            .filter_map(|(_, w)| RecordId::of_holder(w.site.on));
        let named = applied.written().map(|(_, w)| w.record).chain(marked);
        // A record a layer below describes, as std describes each of its own, is described there alone.
        let records: BTreeSet<RecordId> = (named.collect::<BTreeSet<_>>().into_iter())
            .filter(|record| applied.type_of(*record).is_none())
            .collect();
        for record in records {
            let described = applied.describe(typed, record);
            applied.0.own_mut().types.insert(record, described);
        }
        let symbols = typed.signed().names().symbols();
        let decls = symbols.ids().map(Holder::Decl);
        let nodes: Vec<Holder> = decls.chain(symbols.lines().map(Holder::Line)).collect();
        for node in nodes {
            let effects = applied.effects_on(typed, node);
            if !effects.is_empty() {
                applied.0.own_mut().effects.insert(node, effects.into());
            }
        }
        applied
    }

    /// What `record`'s own `via attr` says of it, of whichever layer
    /// declares it.
    fn describe(&self, typed: &Elaborated, record: RecordId) -> AttrType {
        let vocab = typed.vocab();
        let roles = typed.signed().roles();
        let own = self.own(Holder::Decl(record.symbol())).iter();
        let attr = vocab.attr;
        let mark = own
            .map(|id| self.get(*id))
            .find(|w| w.record == attr.record);
        let Some(mark) = mark.cloned() else {
            return AttrType::NotAttr;
        };
        let bodies = typed.bodies();
        let sound = match bodies.open(mark.site) {
            Ok(Some(opened)) => opened.terms,
            Err(why) => return AttrType::Failed(why.clone()),
            // A mark is an attribute written, which has a body.
            Ok(None) => return AttrType::NotAttr,
        };
        // A field the mark does not give takes its default.
        let mut value = |field: FieldId| -> Result<Option<Value>, Reported> {
            let term = match mark.gives(field) {
                Some(term) => sound.term(term),
                None => match bodies.open(Valued::Default(field)) {
                    Ok(Some(default)) => default.root(),
                    Ok(None) => return Ok(None),
                    Err(why) => return Err(why.clone()),
                },
            };
            Ok(term
                .written(typed.signed().names(), typed.signed())
                .and_then(|written| written.into_whole().ok()))
        };
        let fields = [attr.on, attr.repeatable, attr.conflicts, attr.reaches].map(&mut value);
        let [on, repeat, conflicts, reaches] = match fields {
            [Ok(on), Ok(repeat), Ok(conflicts), Ok(reaches)] => [on, repeat, conflicts, reaches],
            [Err(why), ..] | [_, Err(why), ..] | [_, _, Err(why), _] | [.., Err(why)] => {
                return AttrType::Failed(why);
            }
        };
        // A field not known is `Ok(None)`; a known value in a form its declared
        // type rules out is the checker's fault.
        let described = (|| -> Result<Option<AttrVia>, CheckerFault> {
            let (Some(on), Some(repeat), Some(conflicts), Some(reaches)) =
                (on, repeat, conflicts, reaches)
            else {
                return Ok(None);
            };
            let Value::Set(on) = &on else {
                return Err(CheckerFault::UnexpectedForm);
            };
            let kind = |of: &Value| {
                let Value::Variant(fields) = of else {
                    return Err(CheckerFault::UnexpectedForm);
                };
                roles
                    .node_kinds
                    .case(fields.of())
                    .ok_or(CheckerFault::UnexpectedForm)
            };
            let Value::Truth(repeat) = repeat else {
                return Err(CheckerFault::UnexpectedForm);
            };
            let Value::Set(conflicts) = &conflicts else {
                return Err(CheckerFault::UnexpectedForm);
            };
            let Value::Truth(reaches) = reaches else {
                return Err(CheckerFault::UnexpectedForm);
            };
            let record = |of: &Value| {
                let Value::Node(holder) = of else {
                    return Err(CheckerFault::UnexpectedForm);
                };
                Sym::of_holder(*holder)
                    .and_then(RecordId::of)
                    .ok_or(CheckerFault::UnexpectedForm)
            };
            Ok(Some(AttrVia {
                mark: mark.site,
                on: on.iter().map(kind).collect::<Result<_, _>>()?,
                repeat: if repeat { Repeat::Many } else { Repeat::Once },
                conflicts: conflicts.iter().map(record).collect::<Result<_, _>>()?,
                reaches,
            }))
        })();
        match described {
            Ok(Some(described)) => AttrType::Described(described),
            Ok(None) => AttrType::Uncomputed(mark.site),
            Err(fault) => AttrType::Faulted(mark.site, fault),
        }
    }

    /// What is in effect on `node`: each attribute that reaches it, from
    /// itself or a node it stands in, whose type may stand on its kind.
    fn effects_on(&self, typed: &Elaborated, node: Holder) -> Vec<Effect> {
        let symbols = typed.signed().names().symbols();
        let Some(kind) = node.kind() else {
            return Vec::new();
        };
        let mut effects: Vec<(RecordId, Vec<WrittenId>)> = Vec::new();
        let mut at = Some(node);
        while let Some(holder) = at {
            for id in self.own(holder) {
                let record = self.get(*id).record;
                let described = self.type_of(record).and_then(AttrType::described);
                let own_holder = holder == node
                    || matches!(
                        (node, holder),
                        (
                            Holder::Line(LineAt::Case(a, _)),
                            Holder::Line(LineAt::Transition(b))
                        ) if a == b
                    );
                let Some(described) = described.filter(|described| {
                    described.on.contains(&kind) && (described.reaches || own_holder)
                }) else {
                    continue;
                };
                let repeat = described.repeat;
                let same = effects.iter_mut().find(|(of, _)| *of == record);
                match (repeat, same) {
                    (Repeat::Once, Some((_, chain))) => chain.push(*id),
                    (Repeat::Once, None) | (Repeat::Many, _) => effects.push((record, vec![*id])),
                }
            }
            at = match holder {
                Holder::Line(LineAt::Case(t, _)) => Some(Holder::Line(LineAt::Transition(t))),
                _ => holder.parent(symbols).map(Holder::Decl),
            };
        }
        let effect = |(record, chain): (RecordId, Vec<WrittenId>)| Effect {
            record,
            chain: chain.into(),
        };
        effects.into_iter().map(effect).collect()
    }
}

impl Applied {
    /// Each attribute of the attribute type `record` in effect on `node`,
    /// where it is written, the nearest first: none where none is.
    pub(crate) fn chain(&self, node: Holder, record: RecordId) -> Vec<AttrSite> {
        let effect = self.effects(node).iter().find(|one| one.record == record);
        let chain = effect.map_or(&[][..], |effect| &effect.chain);
        chain.iter().map(|id| self.get(*id).site).collect()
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
        match self {
            AttrType::Described(described) => Some(described),
            AttrType::NotAttr
            | AttrType::Failed(_)
            | AttrType::Uncomputed(_)
            | AttrType::Faulted(..) => None,
        }
    }

    /// What is wrong with an attribute of it written on `on`: it is no
    /// attribute type, or its `via attr` does not allow the kind of node
    /// `on` is. None where its `via attr` holds an error, which is shown
    /// as itself, or does not compute, which is asked.
    #[must_use]
    pub(crate) fn misuse(&self, on: Holder) -> Option<AttrMisuse<'_>> {
        match self {
            AttrType::Described(described) => {
                let kind = on.kind();
                let allowed = &described.on;
                (!kind.is_some_and(|kind| allowed.contains(&kind)))
                    .then_some(AttrMisuse::Misplaced { allowed })
            }
            AttrType::NotAttr => Some(AttrMisuse::NotAttr),
            AttrType::Failed(_) | AttrType::Uncomputed(_) | AttrType::Faulted(..) => None,
        }
    }

    /// Whether its `via attr` says it may not share a node with `record`;
    /// false where it describes none.
    #[must_use]
    pub(crate) fn conflicts_with(&self, record: RecordId) -> bool {
        self.described()
            .is_some_and(|described| described.conflicts.contains(&record))
    }

    /// Where its `via attr` is written, with whether what it says
    /// computes or why not. None for a record of no attribute type or one
    /// whose `via attr` holds an error, which is shown as itself.
    #[must_use]
    pub(crate) fn via(&self) -> Option<(AttrSite, Result<(), NoValue>)> {
        match self {
            AttrType::Described(described) => Some((described.mark, Ok(()))),
            AttrType::Uncomputed(site) => Some((*site, Err(NoValue::Undecided(site.at)))),
            AttrType::Faulted(site, fault) => Some((*site, Err(NoValue::Fault(*fault)))),
            AttrType::NotAttr | AttrType::Failed(_) => None,
        }
    }
}
