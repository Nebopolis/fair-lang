//! Attributes as written, flow lines and sends as their owner answers
//! them, each a handle borrowed from the model.

use std::collections::BTreeSet;
use std::marker::PhantomData;

use fair_base::{Cited, CitedText};
use fair_lang_base::{Rational, Reported};
use fair_syntax::NodeRef;

use crate::elaborated::HasTerms as _;
use crate::flow::{FlowItem, FlowLine, FlowLineId};
use crate::form::{AttrParts, AttrSite};
use crate::model::declared::kind;
use crate::term::Opened;
use fair_names::layout::{LaidOut, Layout};
use fair_names::symbols::{
    EffectId, EnumId, FieldId, Group as _, Holder, LineAt, OfHolder as _, OpId, RecordId, Sym,
    Symbols,
};
use fair_terms::{Callee, StepMade, TermRef};
use fair_types::kind::TyId;

use super::Modelled;
use super::applied::{AttrMisuse, Effect, HasAttrs as _, WrittenAttr, WrittenId};
use super::declared::{Any, CallWait, CalleeRef, Declared, Limitable};
use super::flow::{HasFlows as _, Landing, NotTaken, Sent};
use super::handles::{MachineRef, State, StepRef};
use super::machine::{Event, Home};
use super::place::said_through;

/// What an attribute is written on: a declaration, which may have no node of its own, or a
/// line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AttrOn<'m> {
    holder: Holder,
    model: PhantomData<&'m Modelled>,
}

/// A record in effect, with its chain of attributes, nearest first.
pub type InEffect<'m> = (Declared<'m, kind::Record>, Vec<AttrRef<'m>>);

/// An attribute where it is written.
#[derive(Clone, Copy, Debug)]
pub struct AttrRef<'m> {
    model: &'m Modelled,
    id: WrittenId,
}

impl PartialEq for AttrRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.model, other.model) && self.id == other.id
    }
}

impl Eq for AttrRef<'_> {}

impl<'m> AttrRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, id: WrittenId) -> AttrRef<'m> {
        AttrRef { model, id }
    }

    fn written(&self) -> &'m WrittenAttr {
        self.model.applied().get(self.id)
    }

    /// The attribute's site.
    #[must_use]
    pub fn site(&self) -> AttrSite {
        self.written().site
    }

    /// Its record.
    #[must_use]
    pub fn record(&self) -> Declared<'m, kind::Record> {
        Declared::of(self.model, Sym::from(self.written().record))
    }

    /// The node it stands on: a declaration's own form, or a line.
    #[must_use]
    pub fn on(&self) -> NodeRef {
        let site = self.written().site;
        (self.model.signed().names())
            .holder_node(site.on)
            .unwrap_or(site.at)
    }

    /// Whether it is written on `on`.
    #[must_use]
    pub(crate) fn stands_on(&self, on: AttrOn<'m>) -> bool {
        self.written().site.on == on.holder
    }

    /// The declaration it stands on, none for a line.
    #[must_use]
    pub fn on_declared(&self) -> Option<Declared<'m, Any>> {
        let sym = Sym::of_holder(self.written().site.on)?;
        Some(Declared::of(self.model, sym))
    }

    /// Where it is written.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        self.written().site.at
    }

    /// The value it gives `field`, where it gives one and its body reads.
    #[must_use]
    pub(crate) fn gives(&self, field: Declared<'_, kind::Field>) -> Option<TermRef<'m>> {
        let term = self.written().gives(field.id())?;
        Some(self.body()?.terms.term(term))
    }

    /// Whether it writes a value for `field`, whether or not its body reads.
    #[must_use]
    pub(crate) fn sets(&self, field: Declared<'_, kind::Field>) -> bool {
        self.written().gives(field.id()).is_some()
    }

    /// The term that gives `field` on this attribute: the value it writes
    /// where it sets `field` (none where its body does not read), else
    /// `field`'s default where it has one that reads.
    #[must_use]
    pub fn field_or_default(&self, field: Declared<'m, kind::Field>) -> Option<TermRef<'m>> {
        if self.sets(field) {
            self.gives(field)
        } else {
            field.sound().map(|body| body.root())
        }
    }

    /// Whether it is `via met_by`, which states an answer of what carries it.
    #[must_use]
    pub fn states_an_answer(&self) -> bool {
        self.record().id() == self.model.vocab().met_by
    }

    /// Whether this `observed` attribute writes `by` and its body reads.
    #[must_use]
    pub fn observed_writes_by(&self) -> bool {
        let Some(by) = self.model.vocab().observed_by else {
            return false;
        };
        let by = Declared::<kind::Field>::of(self.model, Sym::from(by));
        self.model.observed_mark() == Some(self.record()) && self.gives(by).is_some()
    }

    /// Where it stands, as a message says it: a declaration's path, or a line.
    #[must_use]
    pub fn on_said(&self) -> CitedText<Cited> {
        self.written()
            .site
            .on
            .said(self.model.signed().names().symbols())
    }

    /// The body that holds its values, where it reads.
    #[must_use]
    pub(crate) fn body(&self) -> Option<Opened<'m, AttrParts>> {
        self.model.bodies().sound(self.written().site)
    }

    /// Whether a body is written for it.
    #[must_use]
    pub fn has_body(&self) -> bool {
        self.body().is_some()
    }

    /// What is wrong with it as its record's type allows it to be written
    /// where it is.
    #[must_use]
    pub fn misuse(&self) -> Option<AttrMisuse<'m>> {
        let ty = self.model.applied().type_of(self.record().id())?;
        ty.misuse(self.written().site.on)
    }

    /// Why its body does not read.
    #[must_use]
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        self.model.bodies().failure(self.written().site)
    }
}

/// A field an attribute writes, against the value held by the attribute it
/// inherits, which the written value must equal or, where it is a set, be a
/// subset of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Narrowing<'m> {
    child: AttrRef<'m>,
    parent: AttrRef<'m>,
    field: FieldId,
}

impl<'m> Narrowing<'m> {
    /// Where the value is written.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        self.child.at()
    }

    /// The field.
    #[must_use]
    pub fn field(&self) -> Declared<'m, kind::Field> {
        Declared::of(self.child.model, Sym::from(self.field))
    }

    /// The error of the first of the two attributes whose body does not
    /// read, none where both read.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        self.child.failure().or_else(|| self.parent.failure())
    }

    /// The value written, where its body reads.
    #[must_use]
    pub fn written(&self) -> Option<TermRef<'m>> {
        self.child.gives(self.field())
    }

    /// The value inherited, where its body reads.
    #[must_use]
    pub fn inherited(&self) -> Option<TermRef<'m>> {
        self.parent.gives(self.field())
    }

    /// Whether the field is of type `condition`, whose narrowing is implication
    /// (`child ⇒ parent`) over every state the two conditions read.
    #[must_use]
    pub fn is_condition(&self) -> bool {
        let signed = self.child.model.signed();
        let types = signed.types();
        signed
            .sigs()
            .of(self.field)
            .is_ok_and(|ty| types.ty(*ty).is_condition())
            || self
                .written()
                .is_some_and(|term| types.ty(term.ty()).is_condition())
    }
}

impl Modelled {
    /// Each non-repeatable attribute written again on one node.
    pub fn repeated_attrs(&self) -> impl Iterator<Item = AttrRef<'_>> {
        let mut found = Vec::new();
        for (node, effects) in self.effects() {
            for (_, chain) in &effects {
                for again in chain.iter().skip(1).copied() {
                    if again.stands_on(node) {
                        found.push(again);
                    }
                }
            }
        }
        found.into_iter()
    }

    /// Each pair of conflicting attribute types in effect on one node where at
    /// least one is written on that node: the attribute on the node, the
    /// conflicting record, and the nearest attribute of that record in effect.
    /// A second lifespan attribute on one node also conflicts with the first.
    pub fn attr_conflicts(
        &self,
    ) -> impl Iterator<Item = (AttrRef<'_>, Declared<'_, kind::Record>, AttrRef<'_>)> {
        let lifespan = self.vocab().lifespan.record;
        let mut found = Vec::new();
        for (node, effects) in self.effects() {
            for (record, chain) in &effects {
                let Some(first) = chain.first().copied() else {
                    continue;
                };
                for (other, theirs_chain) in &effects {
                    let Some(theirs) = theirs_chain.first().copied() else {
                        continue;
                    };
                    let mine = first.stands_on(node);
                    if !record.conflicts_with(*other) || !(mine || theirs.stands_on(node)) {
                        continue;
                    }
                    let (at, with, from) = if mine {
                        (first, *other, theirs)
                    } else {
                        (theirs, *record, first)
                    };
                    found.push((at, with, from));
                }
            }
            let mut own_lifespans = effects.iter().filter_map(|(record, chain)| {
                let at = chain.first().copied().filter(|attr| attr.stands_on(node))?;
                let is_lifespan = self
                    .applied()
                    .carries(Holder::Decl(record.id().symbol()), lifespan);
                is_lifespan.then_some((*record, at))
            });
            if let Some((first_record, first_attr)) = own_lifespans.next() {
                for (record, at) in own_lifespans {
                    if !record.conflicts_with(first_record) && !first_record.conflicts_with(record)
                    {
                        found.push((at, first_record, first_attr));
                    }
                }
            }
        }
        found.into_iter()
    }

    /// Each field of an attribute type in effect on one node that no attribute
    /// in its chain sets and that has no default, paired with the nearest
    /// attribute of that record in effect on the node.
    pub fn missing_attr_fields(
        &self,
    ) -> impl Iterator<Item = (AttrRef<'_>, Declared<'_, kind::Field>)> {
        let mut found = Vec::new();
        for (_, effects) in self.effects() {
            for (record, chain) in &effects {
                let Some(first) = chain.first().copied() else {
                    continue;
                };
                for field in record.fields() {
                    let given = chain.iter().any(|attr| attr.sets(field));
                    if !given && field.view().is_none() {
                        found.push((first, field));
                    }
                }
            }
        }
        found.into_iter()
    }

    /// Each field an attribute writes where an attribute it inherits, on
    /// another node, writes it too: for each holder and each record in
    /// effect on it, the nearest attribute where it stands on the holder,
    /// against the nearest inherited attribute that writes the field.
    pub fn narrowings(&self) -> impl Iterator<Item = Narrowing<'_>> {
        self.effects()
            .flat_map(|(node, effects)| effects.into_iter().map(move |(r, c)| (node, r, c)))
            .flat_map(|(node, record, chain)| {
                // A repeatable type's chain holds one attribute, so it asks nothing.
                let child = chain.first().copied().filter(|first| first.stands_on(node));
                let inherited: Vec<_> = (chain.iter().skip(1))
                    .filter(|w| !w.stands_on(node))
                    .copied()
                    .collect();
                let fields: Vec<_> = record.fields().collect();
                child.into_iter().flat_map(move |child| {
                    let inherited = inherited.clone();
                    fields.clone().into_iter().filter_map(move |field| {
                        if !child.sets(field) {
                            return None;
                        }
                        let parent = inherited.iter().find(|w| w.sets(field)).copied()?;
                        Some(Narrowing {
                            child,
                            parent,
                            field: field.id(),
                        })
                    })
                })
            })
    }
}

/// One record in effect on a node with its chain of attributes, nearest first.
fn in_effect<'m>(model: &'m Modelled, effect: &Effect) -> InEffect<'m> {
    let record = Declared::of(model, Sym::from(effect.record));
    let chain = (effect.chain.iter())
        .map(|id| AttrRef::of(model, *id))
        .collect();
    (record, chain)
}

/// A flow line of the design.
#[derive(Clone, Copy, Debug)]
pub struct LineRef<'m> {
    model: &'m Modelled,
    id: FlowLineId,
}

impl PartialEq for LineRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.model, other.model) && self.id == other.id
    }
}

impl Eq for LineRef<'_> {}

/// Why an entry written on a flow line is not raised by its sender.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unraised {
    /// Its sender has no machine and no send in the design raises the item.
    Unsent,
    /// Its sender has no machine and carries `observed`, so it should be marked `outside`.
    NotOutside,
    /// No send of its sender raises the item.
    Unraised,
}

impl<'m> LineRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, id: FlowLineId) -> LineRef<'m> {
        LineRef { model, id }
    }

    fn line(&self) -> &'m FlowLine {
        self.model.flow_lines().get(self.id)
    }

    /// The component it carries from.
    #[must_use]
    pub fn from(&self) -> Declared<'m, kind::Component> {
        Declared::of(self.model, Sym::from(self.line().from))
    }

    /// The component it carries to.
    #[must_use]
    pub fn to(&self) -> Declared<'m, kind::Component> {
        Declared::of(self.model, Sym::from(self.line().to))
    }

    /// Its line.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        self.line().at.into()
    }

    /// The folder/module whose file declares this flow line.
    #[must_use]
    pub fn module(&self) -> Option<Declared<'m, kind::Module>> {
        let id = self
            .model
            .signed()
            .names()
            .module_of_file(self.line().at.file)?;
        Some(Declared::of(self.model, id.symbol()))
    }

    /// The holder naming this flow line.
    #[must_use]
    pub fn holder(&self) -> Holder {
        self.line().holder()
    }

    /// Each item it names.
    pub fn items(&self) -> impl Iterator<Item = Declared<'m, kind::Item>> + use<'m> {
        let model = self.model;
        let named = self.line().items.iter();
        (named.flat_map(|named| named.items().iter()))
            .map(move |item| Declared::of(model, Sym::from(*item)))
    }

    /// The `via delivers` attribute on this flow line and its `as` field, if carried.
    #[must_use]
    pub fn delivers(&self) -> Option<(AttrRef<'m>, Declared<'m, kind::Field>)> {
        let delivers = &self.model.vocab().delivers;
        let written = self
            .model
            .applied()
            .effects(self.holder())
            .iter()
            .find(|effect| effect.record == delivers.record)?
            .chain
            .first()
            .copied()?;
        let field = Declared::of(self.model, Sym::from(delivers.as_field));
        Some((AttrRef::of(self.model, written), field))
    }

    /// Each entry written on it, with its node and the items it names.
    pub(crate) fn entries(
        &self,
    ) -> impl Iterator<Item = (NodeRef, Vec<Declared<'m, kind::Item>>)> + use<'m> {
        let model = self.model;
        (self.line().items.iter()).map(move |named| {
            let items = named.items().iter();
            (
                named.at,
                items
                    .map(|item| Declared::of(model, Sym::from(*item)))
                    .collect(),
            )
        })
    }

    /// Each entry written on this flow line whose items no send of its sender
    /// raises: the entry's node, its first item, and why.
    pub fn unraised(
        &self,
    ) -> impl Iterator<Item = (NodeRef, Declared<'m, kind::Item>, Unraised)> + use<'m> {
        let from = self.from();
        let mut out = Vec::new();
        if from.is_outside() {
            return out.into_iter();
        }
        let model = self.model;
        let sends_of = |item: Declared<'m, kind::Item>,
                        component: Option<Declared<'m, kind::Component>>| {
            model.sends().any(|sent| {
                let matches_from =
                    component.is_none_or(|component| sent.senders().any(|one| one == component));
                // A send whose value does not read may raise it.
                matches_from && sent.sends(item.id()).unwrap_or(true)
            })
        };
        let idle = from.machines().next().is_none();
        for (carried_at, items) in self.entries() {
            let home = Some(from);
            if items.is_empty()
                || !items.iter().all(Declared::raised_by_send)
                || items.iter().any(|i| sends_of(*i, home))
            {
                continue;
            }
            let unsent = idle && !items.iter().any(|i| i.observed() || sends_of(*i, None));
            let why = if unsent {
                Unraised::Unsent
            } else if idle && items.iter().all(Declared::observed) {
                Unraised::NotOutside
            } else {
                Unraised::Unraised
            };
            out.push((carried_at, items[0], why));
        }
        out.into_iter()
    }

    /// Each entry written on it that names an item its receiver takes
    /// nowhere: the entry's node, the first such item, and why.
    pub fn refused(
        &self,
    ) -> impl Iterator<Item = (NodeRef, Declared<'m, kind::Item>, NotTaken)> + use<'m> {
        let (model, to) = (self.model, self.line().to);
        self.entries().filter_map(move |(at, items)| {
            let (item, why) = items.into_iter().find_map(|item| {
                model
                    .flows()
                    .takes(to, item.id())
                    .refused()
                    .then(|| (item, item.id().refusal()))
            })?;
            Some((at, item, why))
        })
    }

    /// Each op a call over it may be: the ops it names, and with `etc`
    /// each op its receiver takes.
    pub fn ops(&self) -> impl Iterator<Item = Declared<'m, kind::Op>> + use<'m> {
        let (model, line) = (self.model, self.line());
        let ops = model.declared::<kind::Op>();
        ops.filter(move |op| model.flows().line_carries(line, FlowItem::Op(op.id())))
    }

    /// The flows to its sender whose items bring the calls this flow's fan-out multiplies:
    /// each flow to its sender carrying an item that starts a step of its sender reaching a
    /// call or send over this flow, or every flow to its sender when no step of its sender
    /// makes one or a step's body holds errors.
    #[must_use]
    pub fn feeds(&self) -> Vec<LineRef<'m>> {
        let sender = self.from();
        let all: Vec<LineRef<'m>> = sender.flows_in().collect();
        if all.is_empty() {
            return all;
        }
        let sender_home = Home::Component(sender.id());
        let mut steps = Vec::new();
        let mut reaches_out = BTreeSet::new();
        let mut intra = Vec::new();
        for machine in sender.machines() {
            let Some(Ok(model)) = machine.model() else {
                return all;
            };
            for step in model.steps() {
                let Ok(crossings) = step.crossings() else {
                    return all;
                };
                let key = (machine.id(), step.id);
                let mut internal_takers = Vec::new();
                for (crossing, _) in crossings {
                    for arrival in crossing.arrivals() {
                        if arrival.landing.line == Some(self.id) {
                            reaches_out.insert(key);
                        }
                        if arrival.landing.to == sender_home {
                            internal_takers.extend(arrival.landing.takers.iter().copied());
                        }
                    }
                }
                if !internal_takers.is_empty() {
                    intra.push((key, internal_takers));
                }
                steps.push((key, step));
            }
        }
        if reaches_out.is_empty() {
            return all;
        }
        loop {
            let before = reaches_out.len();
            for (key, takers) in &intra {
                if takers.iter().any(|taker| reaches_out.contains(taker)) {
                    reaches_out.insert(*key);
                }
            }
            if reaches_out.len() == before {
                break;
            }
        }
        let mut items = BTreeSet::new();
        for (key, step) in steps {
            if !reaches_out.contains(&key) {
                continue;
            }
            for event in step.step.events() {
                items.insert(match event {
                    Event::Op(op) => FlowItem::Op(op),
                    Event::Variant(var) => FlowItem::Event(var),
                });
            }
        }
        let flows = self.model.flows();
        all.into_iter()
            .filter(|in_line| {
                items
                    .iter()
                    .any(|&item| flows.line_carries(in_line.line(), item))
            })
            .collect()
    }

    /// Whether it may carry `item`.
    #[must_use]
    pub(crate) fn may_carry(&self, item: Declared<'_, kind::Item>) -> bool {
        self.line().may_carry(item.id())
    }

    /// Whether what it carries comes from the outside.
    #[must_use]
    pub(crate) fn is_from_outside(&self) -> bool {
        let from = self.model.flows().component(self.line().from);
        from.is_some_and(|from| from.side.is_outside())
    }

    /// Whether `machine` is of the component it leaves.
    #[must_use]
    pub(crate) fn is_from(&self, machine: Declared<'_, kind::Machine>) -> bool {
        machine
            .home()
            .is_some_and(|home| home.id() == self.line().from)
    }

    /// Whether it crosses from another folder or the outside.
    #[must_use]
    pub fn crosses(&self) -> bool {
        let flows = self.model.flows();
        let line = self.line();
        match (flows.component(line.from), flows.component(line.to)) {
            (Some(from), Some(to)) => from.side.is_outside() || from.folder != to.folder,
            (None, _) | (_, None) => false,
        }
    }

    /// Each declaration `marked` picks that what it carries holds, with the path it is held through.
    #[must_use]
    pub fn held_marks(&self, marked: &dyn Fn(Declared<'m, Any>) -> bool) -> Vec<HeldMark<'m>> {
        let mut out = Vec::new();
        for named in &self.line().items {
            for item in named.items() {
                Carried {
                    model: self.model,
                    marked,
                    start: HeldAt::at(item.symbol()),
                    out: &mut out,
                }
                .carry(*item);
            }
        }
        out
    }
}

/// Where a value sits within what an item holds: the item it starts at,
/// and each variant and field it goes through.
#[derive(Clone, Debug)]
struct HeldAt {
    from: Sym,
    through: Vec<Sym>,
}

impl HeldAt {
    const fn at(from: Sym) -> HeldAt {
        HeldAt {
            from,
            through: Vec::new(),
        }
    }

    fn member(&self, member: Sym) -> HeldAt {
        let mut through = self.through.clone();
        through.push(member);
        HeldAt {
            from: self.from,
            through,
        }
    }

    fn said(&self, symbols: &Symbols) -> CitedText<Cited> {
        let item = CitedText::new().cite(symbols.path(self.from));
        said_through(item, self.through.iter().copied(), symbols)
    }
}

/// The declarations `marked` picks that a value holds, the first path to each.
struct HeldWalk<'a, 'm> {
    model: &'m Modelled,
    marked: &'a dyn Fn(Declared<'m, Any>) -> bool,
    seen: BTreeSet<TyId>,
    found: Vec<(Sym, HeldAt)>,
}

impl<'a, 'm> HeldWalk<'a, 'm> {
    fn new(model: &'m Modelled, marked: &'a dyn Fn(Declared<'m, Any>) -> bool) -> Self {
        HeldWalk {
            model,
            marked,
            seen: BTreeSet::new(),
            found: Vec::new(),
        }
    }

    fn mark(&mut self, on: Sym, path: &HeldAt) {
        let picked = (self.marked)(Declared::of(self.model, on));
        if picked && !self.found.iter().any(|(one, _)| *one == on) {
            self.found.push((on, path.clone()));
        }
    }

    fn ty(&mut self, ty: TyId, path: &HeldAt) {
        if !self.seen.insert(ty) {
            return;
        }
        let model = self.model;
        let holds = model.signed().holds(ty);
        for of in holds.records {
            self.record(of, path);
        }
        for of in holds.enums {
            self.enumeration(of, path);
        }
        for part in holds.parts {
            self.ty(part, path);
        }
        // A value of an interface holds what any of its providers holds.
        for of in holds.interfaces {
            let sigs = model.signed().sigs();
            let providers: Vec<TyId> = (model.signed().shapes().provisions_of(of).into_iter())
                .filter_map(|one| sigs.of(one).ok())
                .map(|sig| sig.provider)
                .collect();
            for provider in providers {
                self.ty(provider, path);
            }
        }
    }

    fn record(&mut self, of: RecordId, path: &HeldAt) {
        self.mark(of.symbol(), path);
        let Some(Ok(layout)) = LaidOut::found(self.model.signed().names().layouts(), of) else {
            return;
        };
        let fields: Vec<FieldId> = layout.members().iter().map(|one| one.member).collect();
        for field in fields {
            let path = path.member(field.symbol());
            self.mark(field.symbol(), &path);
            if let Ok(ty) = self.model.signed().sigs().of(field) {
                self.ty(*ty, &path);
            }
        }
    }

    fn enumeration(&mut self, of: EnumId, path: &HeldAt) {
        for variant in self.model.signed().names().symbols().variants(of).to_vec() {
            let Ok(fields) = self.model.signed().sigs().payload(variant) else {
                continue;
            };
            for (field, ty) in fields {
                let path = path.member(variant.symbol()).member(field.symbol());
                self.mark(field.symbol(), &path);
                self.ty(ty, &path);
            }
        }
    }

    fn into_marks(self, back: bool) -> Vec<HeldMark<'m>> {
        let (model, symbols) = (self.model, self.model.signed().names().symbols());
        (self.found.into_iter())
            .map(|(on, path)| HeldMark {
                member: Declared::of(model, on),
                said: path.said(symbols),
                back,
            })
            .collect()
    }
}

/// What the items a line names carry: an op its input there and its result back.
struct Carried<'a, 'm, 'o> {
    model: &'m Modelled,
    marked: &'a dyn Fn(Declared<'m, Any>) -> bool,
    start: HeldAt,
    out: &'o mut Vec<HeldMark<'m>>,
}

impl Carried<'_, '_, '_> {
    fn types(&mut self, types: Vec<TyId>, back: bool) {
        let mut walk = HeldWalk::new(self.model, self.marked);
        for ty in types {
            walk.ty(ty, &self.start);
        }
        self.out.extend(walk.into_marks(back));
    }

    fn carry(&mut self, item: FlowItem) {
        match item {
            FlowItem::Op(op) => {
                let sig = self.model.signed().sigs().of(op).ok();
                let inputs: Vec<TyId> =
                    sig.map_or_default(|sig| sig.inputs.iter().map(|one| one.value.ty).collect());
                let result = sig.and_then(|sig| sig.result.map(|one| one.ty));
                self.types(inputs, false);
                self.types(result.into_iter().collect(), true);
            }
            FlowItem::Event(variant) => {
                let fields = self
                    .model
                    .signed()
                    .sigs()
                    .payload(variant)
                    .unwrap_or_default();
                self.types(fields.into_iter().map(|(_, ty)| ty).collect(), false);
            }
            FlowItem::Data(record) => {
                let mut walk = HeldWalk::new(self.model, self.marked);
                walk.record(record, &self.start);
                self.out.extend(walk.into_marks(false));
            }
        }
    }
}

/// A `send` or a call of an op.
#[derive(Clone, Copy, Debug)]
pub struct SentRef<'m> {
    model: &'m Modelled,
    sent: &'m Sent,
}

impl<'m> SentRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, sent: &'m Sent) -> SentRef<'m> {
        SentRef { model, sent }
    }

    /// Whether this send was written inside a rule (as opposed to a `do` list),
    /// so it may be gated by a condition.
    #[must_use]
    pub(super) const fn in_rule(&self) -> bool {
        matches!(self.sent.made_in, crate::form::BodyKey::Rule(_))
    }

    /// Each component whose body writes it, a step of which makes it where a step makes it at
    /// all: a call a step only reads is written and not made.
    pub fn senders(&self) -> impl Iterator<Item = Declared<'m, kind::Component>> + use<'m> {
        let model = self.model;
        let homes = self.sent.from.iter().copied();
        (homes.filter_map(Home::component))
            .map(move |component| Declared::of(model, Sym::from(component)))
    }

    /// Whether it may carry `item`, which a send whose value does not read cannot say.
    ///
    /// # Errors
    /// The send's value does not read.
    pub(crate) fn sends(&self, item: FlowItem) -> Result<bool, &'m Reported> {
        match self.sent.unread.as_ref() {
            Some(why) => Err(why),
            None => Ok(self.sent.makes.items().contains(&item)),
        }
    }

    /// Whether it calls `op`.
    #[must_use]
    pub fn calls(&self, op: Declared<'_, kind::Op>) -> bool {
        self.sent.makes.call() == Some(op.id())
    }

    /// The call's term.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        self.sent.at
    }

    /// Each item a send's value may be, none for a call.
    pub fn items(&self) -> impl Iterator<Item = Declared<'m, kind::Item>> + use<'m> {
        let model = self.model;
        (self.sent.makes.items().iter()).map(move |item| Declared::of(model, Sym::from(*item)))
    }

    /// The op a call calls, none for a send.
    #[must_use]
    pub fn called(&self) -> Option<Declared<'m, kind::Op>> {
        let op = self.sent.makes.call()?;
        Some(Declared::of(self.model, Sym::from(op)))
    }

    /// Whether a flow from `from` carries an item of the send out of its component.
    #[must_use]
    pub fn leaves(&self, from: Declared<'_, kind::Component>) -> bool {
        let from = Home::Component(from.id());
        let mut landings = self.sent.landings.iter();
        landings.any(|landing| landing.from == from && landing.line.is_some())
    }
}

/// A send or an op call as one step makes it: the row of the flow table, with where it
/// arrives from the step's home and whether the step waits for it.
#[derive(Clone, Copy, Debug)]
pub struct Crossing<'m> {
    pub(crate) row: SentRef<'m>,
    step: StepRef<'m>,
    by: Home,
    waited: bool,
}

impl<'m> Crossing<'m> {
    pub(crate) const fn of(
        step: StepRef<'m>,
        row: SentRef<'m>,
        (by, waited): (Home, bool),
    ) -> Crossing<'m> {
        Crossing {
            row,
            step,
            by,
            waited,
        }
    }

    /// Whether it is a send, and not the call of an op.
    #[must_use]
    pub fn is_send(&self) -> bool {
        self.row.sent.makes.call().is_none()
    }

    /// Whether it arrives at the home of `machine`.
    #[must_use]
    pub fn reaches(&self, machine: MachineRef<'m>) -> bool {
        self.arrivals().any(|arrival| arrival.reaches(machine))
    }

    /// Whether it brings `item` to `machine`.
    pub(crate) fn brings(&self, item: FlowItem, machine: MachineRef<'m>) -> bool {
        let mut arrivals = self.arrivals();
        arrivals.any(|arrival| arrival.landing.item == item && arrival.reaches(machine))
    }

    /// The underlying sent/call row this crossing makes.
    #[must_use]
    pub const fn sent(&self) -> SentRef<'m> {
        self.row
    }

    /// Each place it arrives at from the step's home: for a call, each component a flow from the
    /// sender carries the op to; for a send, each home whose machine takes an event it may
    /// carry, over the flow that carries it or within its folder.
    pub fn arrivals(&self) -> impl Iterator<Item = Arrival<'m>> + use<'m> {
        let (model, by) = (self.row.model, self.by);
        let landings = self.row.sent.landings.iter();
        let here = landings.filter(move |landing| landing.from == by);
        let machine_input = here.filter(|landing| !matches!(landing.item, FlowItem::Data(_)));
        machine_input.map(move |landing| Arrival { model, landing })
    }

    /// How the step waits for it: for the answer of the op it calls, unless the op or an
    /// effect on the path from the step is `via process.detached`, or the call is written in an
    /// effect `via clock.blocking`, whose limit caps it (see `StepRef::blocks`); never for a send.
    #[must_use]
    pub fn waits(&self) -> CallWait {
        let Some(op) = self.row.sent.makes.call().filter(|_| self.waited) else {
            return CallWait::NotWaited;
        };
        let callee = Callee::Made(StepMade::Op(op));
        CalleeRef::of(self.row.model, callee).waits()
    }

    /// Whether the call is answered by an event that each state the step enters leaves on, so
    /// those states wait for it and the step does not.
    ///
    /// # Errors
    /// A send the answer reads does not read.
    pub fn deferred(&self) -> Result<bool, &'m Reported> {
        let entered = self.step.entered();
        if self.row.sent.makes.call().is_none() || entered.is_empty() {
            return Ok(false);
        }
        let mut arrivals = self.arrivals().peekable();
        if arrivals.peek().is_none() {
            return Ok(false);
        }
        let replies: Vec<_> = entered.iter().map(State::reply).collect();
        for arrival in arrivals {
            for reply in &replies {
                let Some(reply) = reply else {
                    return Ok(false);
                };
                if !reply.brought_by(arrival)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

/// What a wait in a state is for: an event of the steps that move out of it, which a send or
/// a call may bring back to its machine.
#[derive(Clone, Debug)]
pub struct Reply<'m> {
    pub(crate) machine: MachineRef<'m>,
    pub(crate) events: Vec<Declared<'m, kind::Event>>,
}

impl<'m> Reply<'m> {
    /// Whether the crossing is that reply: it sends one of the events to the machine.
    ///
    /// # Errors
    /// The send's value does not read.
    pub fn is(&self, crossing: &Crossing<'m>) -> Result<bool, &'m Reported> {
        let mut sends = false;
        for event in &self.events {
            sends |= crossing.row.sends(event.id().item())?;
        }
        Ok(sends
            && crossing
                .arrivals()
                .any(|arrival| arrival.reaches(self.machine)))
    }

    /// Whether `arrival`'s receiver brings one of the events back to the machine: by a flow from
    /// it, or by a send its steps make that arrives at the machine.
    ///
    /// # Errors
    /// A send the answer reads does not read.
    pub(crate) fn brought_by(&self, arrival: Arrival<'m>) -> Result<bool, &'m Reported> {
        let receiver = arrival.receiver();
        let origins = self
            .events
            .iter()
            .flat_map(|event| self.machine.origins(*event));
        if origins.flatten().any(|line| line.from().any() == receiver) {
            return Ok(true);
        }
        let model = self.machine.model;
        let home = model.flows().home(self.machine.of.machine);
        let sender = arrival.landing.to;
        for event in &self.events {
            let item = event.id().item();
            for (_, sent) in model.flows().sent_by(item, sender) {
                if !SentRef::of(model, sent).sends(item)? {
                    continue;
                }
                let reaches = |landing: &Landing| {
                    landing.from == sender && landing.item == item && Some(landing.to) == home
                };
                if sent.landings.iter().any(reaches) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

/// Where a send or an op call arrives: one receiver, with the flow line it
/// crosses and the item it brings.
#[derive(Clone, Copy, Debug)]
pub struct Arrival<'m> {
    model: &'m Modelled,
    landing: &'m Landing,
}

/// One arrival is another where it crosses the same line to the same receiver with the same item.
impl PartialEq for Arrival<'_> {
    fn eq(&self, other: &Self) -> bool {
        let (one, other) = (self.landing, other.landing);
        (one.line, one.to, one.item) == (other.line, other.to, other.item)
    }
}

impl Eq for Arrival<'_> {}

impl<'m> Arrival<'m> {
    pub(crate) const fn of(model: &'m Modelled, landing: &'m Landing) -> Arrival<'m> {
        Arrival { model, landing }
    }

    /// The flow line this arrival crosses, none for an intra-folder send.
    #[must_use]
    pub fn line(&self) -> Option<LineRef<'m>> {
        self.landing.line.map(|id| LineRef::of(self.model, id))
    }

    /// The event variant this arrival brings, none for an op or data.
    #[must_use]
    pub fn item_variant(&self) -> Option<fair_names::symbols::VariantId> {
        self.landing.item.as_event()
    }

    /// The least `most` of the `clock.limit`s in effect on the call it brings, the op's and its
    /// flow line's, each as `value` computes it. None for a send, and where no limit is in effect.
    ///
    /// # Errors
    /// The first limit `value` fails on.
    pub fn limit<E>(
        &self,
        value: impl FnMut(TermRef<'m>) -> Result<Rational, E>,
    ) -> Result<Option<Rational>, E> {
        let FlowItem::Op(op) = self.landing.item else {
            return Ok(None);
        };
        let line = self.landing.line.map(|id| LineRef::of(self.model, id));
        Declared::<kind::Op>::of(self.model, Sym::from(op)).limit(line, value)
    }

    /// Each step of the receiver's machines that takes what it brings: a transition on the op or the event, or the step that serves the op by its rules. None where no machine of the receiver takes it.
    pub fn takers(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        let model = self.model;
        let takers = self.landing.takers.iter();
        takers.filter_map(move |(machine, step)| model.step_of(*machine, *step))
    }

    /// The receiver, as a finding names it: its component, or the folder whose machines take it.
    #[must_use]
    pub fn receiver(&self) -> Declared<'m, Any> {
        let sym = match self.landing.to {
            Home::Component(component) => Sym::from(component),
            Home::Folder(folder) => folder,
        };
        Declared::of(self.model, sym)
    }

    /// Whether it arrives at the home of `machine`: a send there is a reply that machine can take.
    #[must_use]
    pub(crate) fn reaches(&self, machine: MachineRef<'_>) -> bool {
        self.model.flows().home(machine.of.machine) == Some(self.landing.to)
    }

    /// Whether it arrives at the home of `machine` with an event `machine`'s `on` type includes.
    #[must_use]
    pub fn reaches_event(&self, machine: MachineRef<'_>) -> bool {
        if !self.reaches(machine) {
            return false;
        }
        let Some(variant) = self.item_variant() else {
            return false;
        };
        let event = Event::Variant(variant);
        machine.events().any(|e| e.id() == event)
    }
}

/// A declaration a mark picks that a value carried holds.
#[derive(Clone, Debug)]
pub struct HeldMark<'m> {
    member: Declared<'m, Any>,
    said: CitedText<Cited>,
    back: bool,
}

impl<'m> HeldMark<'m> {
    /// The marked declaration.
    #[must_use]
    pub const fn member(&self) -> Declared<'m, Any> {
        self.member
    }

    /// The path it is held through.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        self.said.clone()
    }

    /// Whether it is carried back to the sender, not there.
    #[must_use]
    pub const fn back(&self) -> bool {
        self.back
    }
}

impl<'m> Declared<'m, Any> {
    /// Each declaration `marked` picks that a value of it holds, with the path it is held through.
    #[must_use]
    pub fn held_marks(&self, marked: &dyn Fn(Declared<'m, Any>) -> bool) -> Vec<HeldMark<'m>> {
        let mut walk = HeldWalk::new(self.model, marked);
        let at = HeldAt::at(self.sym());
        if let Some(record) = RecordId::of(self.sym()) {
            walk.record(record, &at);
        } else if let Some(of) = EnumId::of(self.sym()) {
            walk.enumeration(of, &at);
        }
        walk.into_marks(false)
    }
}

impl<'m> Declared<'m, kind::Record> {
    /// Whether its `via attr` says it may not share a node with `other`.
    #[must_use]
    pub(crate) fn conflicts_with(&self, other: Declared<'_, kind::Record>) -> bool {
        let ty = self.model.applied().type_of(self.id());
        ty.is_some_and(|ty| ty.conflicts_with(other.id()))
    }

    /// Where its `via attr` is written, with whether what it says computes.
    #[must_use]
    pub fn via(&self) -> Option<(NodeRef, Result<(), super::value::ModelNoValue<'m>>)> {
        let (site, computes) = self.model.applied().type_of(self.id())?.via()?;
        Some((
            site.at,
            computes.map_err(|why| super::value::ModelNoValue::new(self.model, why)),
        ))
    }

    /// Its fields, a spread's included, in order.
    pub fn fields(&self) -> impl Iterator<Item = Declared<'m, kind::Field>> + use<'m> {
        let model = self.model;
        let laid = LaidOut::found(model.signed().names().layouts(), self.id());
        let fields = laid.and_then(|laid| laid.as_ref().ok()).into_iter();
        (fields.flat_map(|laid| laid.members().iter()))
            .map(move |one| Declared::of(model, Sym::from(one.member)))
    }

    /// The records it spreads.
    pub fn spreads(&self) -> impl Iterator<Item = Declared<'m, kind::Record>> + use<'m> {
        let model = self.model;
        let laid = LaidOut::found(model.signed().names().layouts(), self.id());
        let fields = laid.and_then(|laid| laid.as_ref().ok()).into_iter();
        (fields.flat_map(Layout::spreads))
            .map(move |record| Declared::of(model, Sym::from(*record)))
    }
}

impl<'m> Declared<'m, kind::Event> {
    /// The wait its timer's attribute gives, where a timer raises it; none for an op.
    #[must_use]
    pub fn timer_after(&self) -> Option<TermRef<'m>> {
        let model = self.model;
        let vocab = model.vocab();
        let timer = vocab.timer?;
        let after = vocab.timer_after?;
        let applied = model.applied();
        let written = (applied.own(Holder::Decl(self.sym())).iter())
            .map(|id| applied.get(*id))
            .find(|one| one.record == timer)?;
        let term = written.gives(after)?;
        let opened = model.bodies().sound(written.site)?;
        Some(opened.terms.term(term))
    }
}

impl<'m, K: Limitable> Declared<'m, K> {
    /// How a call of it waits: not at all when `via process.detached` cuts it off.
    #[must_use]
    pub fn waits(&self) -> CallWait {
        let sym = self.sym();
        let made = if let Some(op) = OpId::of(sym) {
            StepMade::Op(op)
        } else if let Some(effect) = EffectId::of(sym) {
            StepMade::Effect(effect)
        } else {
            return CallWait::NotWaited;
        };
        CalleeRef::of(self.model, Callee::Made(made)).waits()
    }

    /// The terms of the `most` of each `clock.limit` in effect on a call of it, over `line`
    /// where one carries the call: the nearest the declaration's chain gives and the nearest
    /// the line's gives. None where the call is not waited for.
    fn limits(&self, line: Option<LineRef<'m>>) -> Vec<TermRef<'m>> {
        if matches!(self.waits(), CallWait::NotWaited) {
            return Vec::new();
        }
        let model = self.model;
        let nodes = self.at().into_iter().chain(line.map(|line| line.at()));
        nodes.filter_map(|node| model.limit_at(node)).collect()
    }

    /// Whether a `clock.limit` is in effect on a call of it over `line`, whatever its value.
    #[must_use]
    pub fn limited(&self, line: Option<LineRef<'m>>) -> bool {
        !self.limits(line).is_empty()
    }

    /// The least `most` of the `clock.limit`s in effect on a call of it, over
    /// `line` where one carries the call, each as `value` computes it. None
    /// where no limit is in effect.
    ///
    /// # Errors
    /// The first limit `value` fails on.
    pub fn limit<E>(
        &self,
        line: Option<LineRef<'m>>,
        mut value: impl FnMut(TermRef<'m>) -> Result<Rational, E>,
    ) -> Result<Option<Rational>, E> {
        let mut least: Option<Rational> = None;
        for term in self.limits(line) {
            let wait = value(term)?;
            least = Some(least.map_or(wait, |least| least.min(wait)));
        }
        Ok(least)
    }
}

impl<'m> Declared<'m, kind::Component> {
    /// Each flow line to it.
    pub fn flows_in(&self) -> impl Iterator<Item = LineRef<'m>> + use<'m> {
        let (model, to) = (self.model, *self);
        model.lines().filter(move |line| line.to() == to)
    }

    /// Whether it is the outside.
    #[must_use]
    pub(crate) fn is_outside(&self) -> bool {
        let row = self.model.flows().component(self.id());
        row.is_some_and(|row| row.side.is_outside())
    }

    /// The machines whose steps are its.
    pub fn machines(&self) -> impl Iterator<Item = Declared<'m, kind::Machine>> + use<'m> {
        let model = self.model;
        let row = model.flows().component(self.id());
        (row.into_iter().flat_map(|row| row.machines.iter()))
            .map(move |machine| Declared::of(model, Sym::from(*machine)))
    }

    /// Whether a machine of it serves `op`.
    #[must_use]
    pub fn serves(&self, op: Declared<'_, kind::Op>) -> bool {
        self.model.flows().served_in(op.id(), self.id())
    }

    /// Whether it routes `item`: it takes `item` itself, or a flow line leaving
    /// it may carry `item`.
    #[must_use]
    pub fn routes(&self, item: Declared<'_, kind::Item>) -> bool {
        self.model.flows().takes(self.id(), item.id()).taken()
            || self
                .model
                .lines()
                .any(|line| line.from() == *self && line.may_carry(item))
    }
}

impl<'m> Declared<'m, kind::Machine> {
    /// The component it is a machine of, where it is one.
    #[must_use]
    pub fn home(&self) -> Option<Declared<'m, kind::Component>> {
        let component = self.model.flows().home(self.id())?.component()?;
        Some(Declared::of(self.model, Sym::from(component)))
    }
}

impl Declared<'_, kind::Item> {
    /// Whether a send raises it: data, or an event its own component's
    /// timer does not raise. An op is called, not sent.
    #[must_use]
    pub(crate) fn raised_by_send(&self) -> bool {
        match self.id() {
            FlowItem::Data(_) => true,
            FlowItem::Event(event) => !self.model.flows().timed(event),
            FlowItem::Op(_) => false,
        }
    }

    /// Whether it carries `observed`.
    #[must_use]
    pub fn observed(&self) -> bool {
        let item: FlowItem = self.id();
        let flows = self.model.flows();
        item.as_event().is_some_and(|event| flows.observed(event))
    }

    /// Whether it is an event of a folder.
    #[must_use]
    pub fn folder_event(&self) -> bool {
        let Some(event) = self.id().as_event() else {
            return false;
        };
        self.model.flows().folder_event(event)
    }
}

impl Modelled {
    /// Each attribute written in the design.
    pub fn written(&self) -> impl Iterator<Item = AttrRef<'_>> {
        (self.applied().written()).map(|(id, _)| AttrRef::of(self, id))
    }

    /// The place of each attribute line whose body holds an error, such as a record name that does not resolve, with the error, which the line already reports.
    pub fn failed_attributes(&self) -> impl Iterator<Item = (NodeRef, &Reported)> + '_ {
        (self.bodies().each::<AttrSite>())
            .filter_map(|(site, viewed)| Some((site.at, viewed.opened().err()?)))
    }

    /// Each holder with the records in effect on it, each with its chain, nearest first.
    pub(crate) fn effects(&self) -> impl Iterator<Item = (AttrOn<'_>, Vec<InEffect<'_>>)> {
        self.applied().nodes().map(move |(holder, effects)| {
            let on = AttrOn {
                holder,
                model: PhantomData,
            };
            let records = effects
                .iter()
                .map(|effect| in_effect(self, effect))
                .collect();
            (on, records)
        })
    }

    /// Each record in effect on `node`, with its chain, nearest first.
    pub fn effects_at(&self, node: NodeRef) -> impl Iterator<Item = InEffect<'_>> {
        let declared = self
            .declared_at(node)
            .map(|declared| Holder::Decl(declared.sym()));
        let line = |line: &LineAt| line.node() == node;
        let holder = declared.or_else(|| {
            self.signed()
                .names()
                .symbols()
                .lines()
                .find(line)
                .map(Holder::Line)
        });
        let effects = holder.map_or(&[][..], |holder| self.applied().effects(holder));
        effects.iter().map(move |effect| in_effect(self, effect))
    }

    /// The nearest attribute of `record` in effect on `node`.
    pub fn nearest(
        &self,
        node: NodeRef,
        record: Declared<'_, kind::Record>,
    ) -> Option<AttrRef<'_>> {
        let (_, chain) = self.effects_at(node).find(|(found, _)| *found == record)?;
        chain.first().copied()
    }

    /// The term of the `most` of the nearest `clock.limit` in effect on `node`, where one is.
    pub fn limit_at(&self, node: NodeRef) -> Option<TermRef<'_>> {
        let vocab = self.vocab();
        let (limit, most) = (vocab.limit?, vocab.limit_most?);
        let limit = Declared::<kind::Record>::of(self, Sym::from(limit));
        let most = Declared::<kind::Field>::of(self, Sym::from(most));
        self.nearest(node, limit)?.gives(most)
    }

    /// The node of each line that declares no symbol.
    pub fn line_nodes(&self) -> impl Iterator<Item = NodeRef> {
        (self.signed().names().symbols().lines()).map(LineAt::node)
    }

    /// Each flow line of the design.
    pub fn lines(&self) -> impl Iterator<Item = LineRef<'_>> {
        (self.flow_lines().iter()).map(|(id, _)| LineRef::of(self, id))
    }

    /// Each send and op call written in the design, those a step only reads as well.
    pub fn sends(&self) -> impl Iterator<Item = SentRef<'_>> {
        (self.flows().sent()).map(|(_, sent)| SentRef::of(self, sent))
    }

    /// Each attribute type.
    pub fn attr_types(&self) -> impl Iterator<Item = Declared<'_, kind::Record>> {
        (self.applied().types()).map(|(record, _)| Declared::of(self, Sym::from(record)))
    }
}
