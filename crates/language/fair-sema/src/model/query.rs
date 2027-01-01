//! General design-query functions over [`Modelled`], backing std's `ModelFn`
//! primitives (`inside`, `owner_of`, `imports_of`, `steps_of`, `calls_of`,
//! `reads_of`, `writes_of`, `ends_machine`, `served_by`, `open_in`,
//! `carried_to`, `carried_back`, `held_in`) and break-node formatting.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText};
use fair_lang_base::Reported;
use fair_names::layout::LaidOut;
use fair_names::symbols::{
    AliasId, AnswerId, Callable, ComponentId, Doer, EffectId, EnumId, FieldId, FnId, Group as _,
    Holder, InterfaceId, LineAt, MachineId, MethodId, ModuleId, OfHolder as _, OpId, RecordId,
    RuleId, Sym, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{Atom, Callee, Form, Provided, ReadBy, StepMade, TermRef};
use fair_types::kind::{NameTarget, RefTy, TyForm, TyId};

use super::flow::HasFlows as _;
use super::handles::StepRef;
use super::place::{Place, Reach, ReachesAll};
use super::{HasMachines as _, Modelled, machine};
use crate::flow::FlowItem;
use crate::form::Valued;

/// Why a design query has no answer.
#[derive(Clone, Debug)]
pub enum QueryErr {
    /// The design holds a syntax or type error that already reports itself.
    Error(Reported),
    /// The model cannot decide for this declaration (becomes `model.undecided`).
    Model(Sym),
    /// The model cannot decide at this node (becomes `model.undecided`).
    At(NodeRef),
    /// The argument is not of a node kind the query accepts.
    Invalid,
}

impl Modelled {
    /// The immediate enclosing declaration of `node`: for a machine declared
    /// `of c`, its component `c`; otherwise its parent declaration.
    #[must_use]
    pub fn owner_of(&self, node: Holder) -> Option<Holder> {
        let names = self.signed().names();
        let symbols = names.symbols();
        let sym = match node {
            Holder::Decl(sym) => MachineId::of(sym)
                .and_then(|m| names.machine_component(m))
                .map(Sym::from)
                .or_else(|| node.parent(symbols)),
            Holder::Line(_) => node.parent(symbols),
        }?;
        Some(Holder::Decl(sym))
    }

    /// Every node inside `container` (without crossing into child folders)
    /// whose kind or value record matches the reference type `ty`.
    ///
    /// # Errors
    /// `ty` is not a `KIND[...]` or `NAME[...]` reference type.
    pub fn inside(&self, container: Holder, ty: TyId) -> Result<BTreeSet<Holder>, QueryErr> {
        let signed = self.signed();
        let types = signed.types();
        let names = signed.names();
        let symbols = names.symbols();
        let TyForm::Ref(form) = types.kind(types.unrefined(ty)) else {
            return Err(QueryErr::Invalid);
        };
        let matches = |holder: Holder| -> Result<bool, QueryErr> {
            match form {
                RefTy::Kind(kinds) => Ok(holder.kind().is_some_and(|k| kinds.contains(&k))),
                RefTy::Name(NameTarget::Values(records)) => {
                    let Some(declared) = holder
                        .declaration()
                        .and_then(|sym| signed.declared_ty(sym))
                        .and_then(|t| types.ty(t).laid_out_by())
                    else {
                        return Ok(false);
                    };
                    let layouts = names.layouts();
                    Ok(records.iter().any(|&record| {
                        declared == record
                            || matches!(
                                LaidOut::found(layouts, declared),
                                Some(Ok(laid)) if laid.taken(record).next().is_some()
                            )
                    }))
                }
                _ => Err(QueryErr::Invalid),
            }
        };
        // Reject non-KIND/NAME reference types immediately even if container is empty.
        if !matches!(form, RefTy::Kind(_) | RefTy::Name(NameTarget::Values(_))) {
            return Err(QueryErr::Invalid);
        }
        let in_design = container
            .declaration()
            .is_none_or(|sym| symbols.is_design(sym));
        let decls: Vec<Holder> = if in_design {
            symbols.design_ids().map(Holder::Decl).collect()
        } else {
            symbols.every_id().map(Holder::Decl).collect()
        };
        let lines: Vec<Holder> = if in_design {
            symbols.lines().map(Holder::Line).collect()
        } else {
            symbols.all_lines().map(Holder::Line).collect()
        };
        let mut out = BTreeSet::new();
        for candidate in decls.into_iter().chain(lines) {
            if matches(candidate)? && self.is_inside(candidate, container) {
                out.insert(candidate);
            }
        }
        Ok(out)
    }

    /// Whether `candidate` lies under `container` without passing through an
    /// intermediate folder.
    fn is_inside(&self, candidate: Holder, container: Holder) -> bool {
        let mut cur = self.owner_of(candidate);
        while let Some(owner) = cur {
            if owner == container {
                return true;
            }
            if Sym::of_holder(owner).is_some_and(|s| ModuleId::of(s).is_some()) {
                return false;
            }
            cur = self.owner_of(owner);
        }
        false
    }

    /// Folders and `extra.*` modules imported by `folder`.
    ///
    /// # Errors
    /// `node` is not a folder.
    pub fn imports_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let module = ModuleId::of_holder(node).ok_or(QueryErr::Invalid)?;
        Ok(self
            .signed()
            .names()
            .imported_modules(module)
            .into_iter()
            .map(|m| Holder::Decl(m.symbol()))
            .collect())
    }

    /// Transition cases of a machine, or transition cases plus served-op rules
    /// of a component.
    ///
    /// # Errors
    /// `node` is neither a machine nor a component.
    pub fn steps_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let symbols = self.signed().names().symbols();
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        if let Some(machine) = MachineId::of(sym) {
            return Ok(self.machine_step_lines(machine).collect());
        }
        let component = ComponentId::of(sym).ok_or(QueryErr::Invalid)?;
        let mut out = BTreeSet::new();
        if let Some(comp) = self.flows().component(component) {
            for &machine in &comp.machines {
                out.extend(self.machine_step_lines(machine));
            }
        }
        for (rule, viewed) in self.bodies().every::<RuleId>() {
            let parts = &viewed.parts().parts;
            let served = parts
                .ops()
                .any(|op| self.flows().served_in(op, component));
            if served && symbols.component_of(rule) == Some(component) && parts.doer().is_none() {
                out.insert(Holder::Decl(rule.symbol()));
            }
        }
        Ok(out)
    }

    /// All transition / case line holders belonging to `machine`.
    fn machine_step_lines(&self, machine: MachineId) -> impl Iterator<Item = Holder> + '_ {
        let symbols = self.signed().names().symbols();
        let target = machine.symbol();
        symbols.lines().filter_map(move |line| {
            let holder = Holder::Line(line);
            (matches!(line, LineAt::Transition(_) | LineAt::Case(..))
                && holder.parent(symbols) == Some(target))
            .then_some(holder)
        })
    }

    /// Step-making callees called by `node`, in order.
    ///
    /// # Errors
    /// `node` is not a callable/step kind, or its body or machine model failed.
    pub fn calls_of(&self, node: Holder) -> Result<Vec<Holder>, QueryErr> {
        match node {
            Holder::Line(line) => {
                let step = self.step_of_line(line)?;
                if let Err(why) = &step.step.guard {
                    return Err(QueryErr::Error(why.clone()));
                }
                let mut out = Vec::new();
                for call in &step.step.calls {
                    match call.site().call() {
                        Some(found) if found.callee.makes_step() => {
                            out.push(Holder::Decl(found.callee.symbol()));
                        }
                        Some(_) => {}
                        None if call.site().is_unwind() => {}
                        None => return Err(QueryErr::Model(step.machine.of.machine.symbol())),
                    }
                }
                Ok(out)
            }
            Holder::Decl(sym) => {
                if let Some(rule) = RuleId::of(sym) {
                    return self.rule_calls(rule);
                }
                if let Some(effect) = EffectId::of(sym) {
                    return self.doer_calls(Doer::Effect(effect));
                }
                if let Some(method) = MethodId::of(sym) {
                    let doer = Doer::Method(method);
                    return if self.try_signature(Callee::from(doer)).is_some() {
                        self.doer_calls(doer)
                    } else {
                        self.check_callable_sound(Callable::Method(method))?;
                        Ok(Vec::new())
                    };
                }
                if let Some(answer) = AnswerId::of(sym) {
                    let doer = Doer::Answer(answer);
                    return if self.try_signature(Callee::from(doer)).is_some() {
                        self.doer_calls(doer)
                    } else {
                        self.check_callable_sound(Callable::Answer(answer))?;
                        Ok(Vec::new())
                    };
                }
                if let Some(op) = OpId::of(sym) {
                    let sig = self
                        .signed()
                        .sigs()
                        .of(op)
                        .map_err(|why| QueryErr::Error(why.clone()))?;
                    if !sig.made() {
                        return Ok(Vec::new());
                    }
                    let mut out = Vec::new();
                    for (rule, _) in self.promised(ReadBy::Op(op)) {
                        out.extend(self.rule_calls(rule)?);
                    }
                    return Ok(out);
                }
                Err(QueryErr::Invalid)
            }
        }
    }

    fn rule_calls(&self, rule: RuleId) -> Result<Vec<Holder>, QueryErr> {
        let Some(viewed) = self.bodies().view(rule) else {
            self.check_not_broken(rule.symbol())?;
            return Ok(Vec::new());
        };
        let opened = viewed
            .opened()
            .map_err(|why| QueryErr::Error(why.clone()))?;
        let mut out = Vec::new();
        for term in opened.when().into_iter().chain([opened.then()]) {
            let (calls, _) = term.step_effects(self.signed());
            out.extend(calls.into_iter().map(|c| Holder::Decl(c.callee.symbol())));
        }
        Ok(out)
    }

    fn doer_calls(&self, doer: Doer) -> Result<Vec<Holder>, QueryErr> {
        if let Err(why) = self.bodies().open(doer) {
            return Err(QueryErr::Error(why.clone()));
        }
        let callee = Callee::from(doer);
        let fp = self.footprint(callee);
        if fp.lists_calls() {
            let mut out = Vec::new();
            for site in fp.does() {
                match site.call() {
                    Some(found) if found.callee.makes_step() => {
                        out.push(Holder::Decl(found.callee.symbol()));
                    }
                    Some(_) => {}
                    None if site.is_unwind() => {}
                    None => return Err(QueryErr::Model(doer.symbol())),
                }
            }
            return Ok(out);
        }
        let mut out = Vec::new();
        for rule in self.stated_of(callee) {
            out.extend(self.rule_calls(rule)?);
        }
        Ok(out)
    }

    /// Places read by `node` (transition, rule, effect, function, op, or definition).
    ///
    /// # Errors
    /// `node` is not a readable kind, its body failed, or its read reach is open.
    pub fn reads_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        self.reach_of(node, false)
    }

    /// Places written by `node` (transition, rule, effect, op, or definition).
    ///
    /// # Errors
    /// `node` is not a writable kind, its body failed, or its write reach is open.
    pub fn writes_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        self.reach_of(node, true)
    }

    fn reach_of(&self, node: Holder, writes: bool) -> Result<BTreeSet<Holder>, QueryErr> {
        match node {
            Holder::Line(line) => {
                let step = self.step_of_line(line)?;
                if let Err(why) = &step.step.guard {
                    return Err(QueryErr::Error(why.clone()));
                }
                let reach = if writes {
                    &step.step.writes
                } else {
                    &step.step.reads
                };
                self.reach_nodes(reach)
            }
            Holder::Decl(sym) => {
                if let Some(rule) = RuleId::of(sym) {
                    let Some(viewed) = self.bodies().view(rule) else {
                        self.check_not_broken(sym)?;
                        return Ok(BTreeSet::new());
                    };
                    viewed
                        .opened()
                        .map_err(|why| QueryErr::Error(why.clone()))?;
                    let parts = &viewed.parts().parts;
                    let owner = viewed.built().owner();
                    let doer = parts
                        .machine()
                        .map_or_else(Place::doer, |m| Place::instance(self, m));
                    let terms: Vec<_> = parts.when.into_iter().chain([parts.then]).collect();
                    let reach = if writes {
                        let mut r =
                            self.model
                                .effects
                                .writes(self, viewed, (owner, &doer), &[parts.then]);
                        r.join(machine::primed(viewed, &doer, &terms));
                        r
                    } else {
                        self.model.effects.reads(self, viewed, (owner, &doer), &terms)
                    };
                    return self.reach_nodes(&reach);
                }
                let fp = self.callee_footprint(sym, writes)?;
                let reach = if writes { fp.writes() } else { fp.reads() };
                self.reach_nodes(reach)
            }
        }
    }

    fn callee_footprint(&self, sym: Sym, writes: bool) -> Result<&super::effects::Footprint, QueryErr> {
        if let Some(effect) = EffectId::of(sym) {
            return Ok(self.footprint(Callee::from(Doer::Effect(effect))));
        }
        if let Some(function) = FnId::of(sym) {
            return if writes {
                Err(QueryErr::Invalid)
            } else {
                Ok(self.footprint(Callee::Fn(function)))
            };
        }
        if let Some(method) = MethodId::of(sym) {
            return self
                .try_signature(Callee::from(Doer::Method(method)))
                .or_else(|| self.try_signature(Callee::Method(method)))
                .ok_or(QueryErr::Model(sym));
        }
        if let Some(answer) = AnswerId::of(sym) {
            return self
                .try_signature(Callee::from(Doer::Answer(answer)))
                .or_else(|| self.try_signature(Callee::Provided(Provided::Answer(answer))))
                .ok_or(QueryErr::Model(sym));
        }
        if let Some(op) = OpId::of(sym) {
            self.signed()
                .sigs()
                .of(op)
                .map_err(|why| QueryErr::Error(why.clone()))?;
            return self
                .try_signature(Callee::Made(StepMade::Op(op)))
                .or_else(|| self.try_signature(Callee::Made(StepMade::Provided(Provided::Contract(op)))))
                .or_else(|| self.try_signature(Callee::Provided(Provided::Contract(op))))
                .ok_or(QueryErr::Model(sym));
        }
        Err(QueryErr::Invalid)
    }

    fn reach_nodes(&self, reach: &Reach) -> Result<BTreeSet<Holder>, QueryErr> {
        if let Some(places) = reach.places() {
            return Ok(places
                .iter()
                .filter_map(|place| place.root().node_sym().map(Holder::Decl))
                .collect());
        }
        Err(match reach.everything_why() {
            Some(why) => self.reaches_all_err(why),
            None => QueryErr::Invalid,
        })
    }

    fn reaches_all_err(&self, why: ReachesAll) -> QueryErr {
        match why.origin() {
            Ok((sym, true)) => self
                .failure_of(sym)
                .map_or(QueryErr::Model(sym), QueryErr::Error),
            Ok((sym, false)) => QueryErr::Model(sym),
            Err(at) => QueryErr::At(at),
        }
    }

    /// Whether the transition case `node` ends its machine (`exit` or terminal state).
    ///
    /// # Errors
    /// `node` is not a transition case, or its machine/target/terminal states failed.
    pub fn ends_machine(&self, node: Holder) -> Result<bool, QueryErr> {
        let Holder::Line(line) = node else {
            return Err(QueryErr::Invalid);
        };
        let step = self.step_of_line(line)?;
        step.step
            .to
            .as_ref()
            .map_err(|why| QueryErr::Error(why.clone()))?;
        step.machine
            .of
            .line
            .terminal
            .as_ref()
            .map_err(|why| QueryErr::Error(why.clone()))?;
        Ok(step.ends_run())
    }

    /// Components whose machines or rules serve the op `node`.
    ///
    /// # Errors
    /// `node` is not an op.
    pub fn served_by(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        if let Some(op) = OpId::of(sym) {
            return Ok(self
                .flows()
                .serving_components(op)
                .map(|c| Holder::Decl(c.symbol()))
                .collect());
        }
        if MethodId::of(sym).is_some() {
            return Ok(BTreeSet::new());
        }
        Err(QueryErr::Invalid)
    }

    /// Each function, op, const, and rule in words that `node` rests on at any
    /// depth and that the design gives no body or value.
    ///
    /// # Errors
    /// `node` is not a rule, function, or op, or a reached body failed to elaborate.
    pub fn open_in(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let mut walk = OpenWalk {
            model: self,
            open: BTreeSet::new(),
            seen_callables: BTreeSet::new(),
            seen_atoms: BTreeSet::new(),
        };
        if let Some(rule) = RuleId::of(sym) {
            let Some(viewed) = self.bodies().view(rule) else {
                self.check_not_broken(sym)?;
                walk.open.insert(Holder::Decl(sym));
                return Ok(walk.open);
            };
            let opened = viewed
                .opened()
                .map_err(|why| QueryErr::Error(why.clone()))?;
            let parts = &viewed.parts().parts;
            if let Some(under) = parts.callable() {
                walk.visit_callable(under)?;
            }
            if let Some(doer) = parts.doer() {
                walk.open.insert(Holder::Decl(doer.symbol()));
            }
            for op in parts.ops() {
                walk.open.insert(Holder::Decl(op.symbol()));
            }
            let terms: Vec<TermRef<'_>> = opened.when().into_iter().chain([opened.then()]).collect();
            if terms
                .iter()
                .flat_map(|t| t.descendants())
                .any(|t| matches!(t.form(), Form::Undecided(_)))
            {
                walk.open.insert(Holder::Decl(sym));
            }
            walk.visit_terms(terms)?;
            return Ok(walk.open);
        }
        if let Some(function) = FnId::of(sym) {
            walk.visit_callable(Callable::Fn(function))?;
            return Ok(walk.open);
        }
        if let Some(method) = MethodId::of(sym) {
            walk.visit_callable(Callable::Method(method))?;
            return Ok(walk.open);
        }
        if let Some(op) = OpId::of(sym) {
            self.signed()
                .sigs()
                .of(op)
                .map_err(|why| QueryErr::Error(why.clone()))?;
            walk.open.insert(Holder::Decl(sym));
            return Ok(walk.open);
        }
        Err(QueryErr::Invalid)
    }

    /// Records and fields carried forward along the flow `node`.
    ///
    /// # Errors
    /// `node` is not a flow, or an item's type/layout failed.
    pub fn carried_to(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        self.carried(node, false)
    }

    /// Records and fields answered back along the flow `node`.
    ///
    /// # Errors
    /// `node` is not a flow, or an item's type/layout failed.
    pub fn carried_back(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        self.carried(node, true)
    }

    fn carried(&self, node: Holder, back: bool) -> Result<BTreeSet<Holder>, QueryErr> {
        let line = self.line_of(node).ok_or(QueryErr::Invalid)?;
        let mut walk = HoldWalk::new(self);
        for item in line.items() {
            match item.id() {
                FlowItem::Op(op) => {
                    let sig = self
                        .signed()
                        .sigs()
                        .of(op)
                        .map_err(|why| QueryErr::Error(why.clone()))?;
                    if back {
                        if let Some(res) = sig.result {
                            walk.ty(res.ty)?;
                        }
                    } else {
                        for input in &sig.inputs {
                            walk.ty(input.value.ty)?;
                        }
                    }
                }
                FlowItem::Event(variant) if !back => {
                    walk.variant(variant)?;
                }
                FlowItem::Data(record) if !back => {
                    walk.record(record)?;
                }
                FlowItem::Event(_) | FlowItem::Data(_) => {}
            }
        }
        Ok(walk.found)
    }

    /// Records and fields held at any depth in `node` (including `node` itself
    /// when `node` is a record or field).
    ///
    /// # Errors
    /// `node` is not a type/field/variant/interface declaration, or a layout/signature failed.
    pub fn held_in(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let mut walk = HoldWalk::new(self);
        if let Some(record) = RecordId::of(sym) {
            walk.record(record)?;
        } else if let Some(enumeration) = EnumId::of(sym) {
            walk.enumeration(enumeration)?;
        } else if let Some(field) = FieldId::of(sym) {
            walk.found.insert(Holder::Decl(sym));
            let ty = *self
                .signed()
                .sigs()
                .of(field)
                .map_err(|why| QueryErr::Error(why.clone()))?;
            walk.ty(ty)?;
        } else if let Some(variant) = VariantId::of(sym) {
            walk.variant(variant)?;
        } else if let Some(alias) = AliasId::of(sym) {
            let ty = *self
                .signed()
                .sigs()
                .of(alias)
                .map_err(|why| QueryErr::Error(why.clone()))?;
            walk.ty(ty)?;
        } else if let Some(interface) = InterfaceId::of(sym) {
            walk.interface(interface)?;
        } else {
            return Err(QueryErr::Invalid);
        }
        Ok(walk.found)
    }

    /// Formats a node value as the design names it: declarations by full path
    /// (so fields include their owner), transitions and flows by their source line.
    #[must_use]
    pub fn format_holder(&self, holder: Holder) -> CitedText<Cited> {
        let names = self.signed().names();
        let symbols = names.symbols();
        let files = names.files();
        match holder {
            Holder::Decl(sym) => CitedText::new().cite(symbols.path(sym)),
            Holder::Line(LineAt::Transition(at)) => files
                .node(at)
                .and_then(|node| node.line_text(None))
                .map_or_else(
                    || holder.as_value(symbols),
                    |text| CitedText::new().text("`").text(&text).text("`"),
                ),
            Holder::Line(LineAt::Case(at, nth)) => files
                .node(at)
                .and_then(|node| node.line_text(Some(nth)))
                .map_or_else(
                    || holder.as_value(symbols),
                    |text| CitedText::new().text("`").text(&text).text("`"),
                ),
            Holder::Line(LineAt::Flow(at)) => files
                .node(at)
                .and_then(|node| node.line_text())
                .map_or_else(
                    || holder.as_value(symbols),
                    |text| CitedText::new().text("`").text(&text).text("`"),
                ),
        }
    }

    /// Picks the design node where a model-rule break or undecided finding
    /// stands: the first bound design node, advancing to any later bound design
    /// node strictly contained inside the current one.
    #[must_use]
    pub fn place_model_bindings(
        &self,
        bindings: &[(fair_base::Name, super::value::ModelValue<'_>)],
    ) -> Option<NodeRef> {
        let mut best: Option<(Holder, NodeRef)> = None;
        for (_, value) in bindings {
            let fair_value::EvalValue::Node(holder) = *value.raw() else {
                continue;
            };
            let Some(node) = self.holder_design_node(holder) else {
                continue;
            };
            match best {
                None => best = Some((holder, node)),
                Some((cur, _)) if self.is_contained_in(holder, cur) => {
                    best = Some((holder, node));
                }
                Some(_) => {}
            }
        }
        best.map(|(_, node)| node)
    }

    fn holder_design_node(&self, holder: Holder) -> Option<NodeRef> {
        let names = self.signed().names();
        let symbols = names.symbols();
        match holder {
            Holder::Line(line) => {
                let at = line.node();
                (!at.file.is_std()).then_some(at)
            }
            Holder::Decl(sym) => {
                if !symbols.is_design(sym) {
                    return None;
                }
                if let Some(at) = symbols.node(sym) {
                    return (!at.file.is_std()).then_some(at);
                }
                if let Some(field) = FieldId::of(sym) {
                    let at = NodeRef::from(symbols.at(field).name);
                    return (!at.file.is_std()).then_some(at);
                }
                if let Some(variant) = VariantId::of(sym) {
                    let at = NodeRef::from(symbols.at(variant));
                    return (!at.file.is_std()).then_some(at);
                }
                let module = ModuleId::of(sym)?;
                let folder = names.folder_of(module)?;
                names
                    .files()
                    .parsed()
                    .sources()
                    .find(|(_, src)| src.folder() == &folder)
                    .and_then(|(_, src)| src.file().first_node())
            }
        }
    }

    fn is_contained_in(&self, inner: Holder, outer: Holder) -> bool {
        let mut cur = self.owner_of(inner);
        while let Some(owner) = cur {
            if owner == outer {
                return true;
            }
            cur = self.owner_of(owner);
        }
        false
    }

    fn step_of_line(&self, line: LineAt) -> Result<StepRef<'_>, QueryErr> {
        let (trans, nth) = match line {
            LineAt::Transition(t) => (t, 0),
            LineAt::Case(t, n) => (t, n),
            LineAt::Flow(_) => return Err(QueryErr::Invalid),
        };
        let symbols = self.signed().names().symbols();
        let machine = Holder::Line(line)
            .parent(symbols)
            .and_then(MachineId::of)
            .ok_or(QueryErr::Invalid)?;
        let model = match self.machine(machine) {
            Some(Ok(model)) => model,
            Some(Err(why)) => return Err(QueryErr::Error(why.clone())),
            None => return Err(QueryErr::Model(machine.symbol())),
        };
        let target = NodeRef::from(trans);
        for id in model.of.steps.ids() {
            let step = model.of.steps.get(id);
            if step.line.as_ref().is_some_and(|c| c.step.0 == target)
                && step.by.as_case() == Some(nth)
            {
                return Ok(StepRef {
                    machine: model,
                    id,
                    step,
                });
            }
        }
        Err(QueryErr::Model(machine.symbol()))
    }

    fn check_not_broken(&self, sym: Sym) -> Result<(), QueryErr> {
        match self.signed().names().symbols().broken(sym) {
            Some(why) => Err(QueryErr::Error(why.clone())),
            None => Ok(()),
        }
    }

    fn check_callable_sound(&self, of: Callable) -> Result<(), QueryErr> {
        match self.bodies().open(of) {
            Err(why) => Err(QueryErr::Error(why.clone())),
            Ok(_) => self.check_not_broken(of.symbol()),
        }
    }

    fn failure_of(&self, sym: Sym) -> Option<Reported> {
        if let Some(why) = self.signed().names().symbols().broken(sym) {
            return Some(why.clone());
        }
        let bodies = self.bodies();
        if let Some(rule) = RuleId::of(sym) {
            return bodies.failure(rule).cloned();
        }
        if let Some(callable) = Callable::of(sym)
            && let Some(why) = bodies.failure(callable)
        {
            return Some(why.clone());
        }
        if let Some(doer) = Doer::of(sym)
            && let Some(why) = bodies.failure(doer)
        {
            return Some(why.clone());
        }
        if let Some(machine) = MachineId::of(sym)
            && let Some(Err(why)) = self.machine(machine)
        {
            return Some(why.clone());
        }
        None
    }
}

struct OpenWalk<'m> {
    model: &'m Modelled,
    open: BTreeSet<Holder>,
    seen_callables: BTreeSet<Callable>,
    seen_atoms: BTreeSet<Sym>,
}

impl<'m> OpenWalk<'m> {
    fn is_computed(&self, callable: Callable) -> bool {
        match callable {
            Callable::Fn(f) => self.model.vocab().computes(f),
            Callable::Method(_) | Callable::Answer(_) => false,
        }
    }

    fn visit_callable(&mut self, callable: Callable) -> Result<(), QueryErr> {
        if !self.seen_callables.insert(callable) {
            return Ok(());
        }
        if self.is_computed(callable) {
            return Ok(());
        }
        let Some(viewed) = self.model.bodies().view(callable) else {
            self.model.check_not_broken(callable.symbol())?;
            if !self.model.bodies().frame_writes(callable) {
                self.open.insert(Holder::Decl(callable.symbol()));
            }
            return Ok(());
        };
        let opened = viewed
            .opened()
            .map_err(|why| QueryErr::Error(why.clone()))?;
        let roots: Vec<TermRef<'m>> = opened.roots().collect();
        if roots
            .iter()
            .flat_map(|t| t.descendants())
            .any(|t| matches!(t.form(), Form::Undecided(_)))
        {
            self.open.insert(Holder::Decl(callable.symbol()));
        }
        self.visit_terms(roots)
    }

    fn visit_terms(&mut self, terms: Vec<TermRef<'m>>) -> Result<(), QueryErr> {
        let sigs = self.model.signed().sigs();
        for root in terms {
            for term in root.descendants() {
                match term.form() {
                    Form::Call(callee, _, _) => match callee.read_by(sigs) {
                        Some(ReadBy::Fn(f)) => self.visit_callable(Callable::Fn(f))?,
                        Some(ReadBy::Method(m)) => self.visit_callable(Callable::Method(m))?,
                        Some(ReadBy::Answer(a)) => self.visit_callable(Callable::Answer(a))?,
                        Some(ReadBy::Op(op)) => {
                            self.open.insert(Holder::Decl(op.symbol()));
                        }
                        None => match callee {
                            Callee::Made(StepMade::Op(op)) => {
                                self.open.insert(Holder::Decl(op.symbol()));
                            }
                            Callee::Made(StepMade::Effect(e)) => {
                                let fp = self.model.footprint(callee);
                                if !fp.lists_calls() {
                                    self.open.insert(Holder::Decl(e.symbol()));
                                }
                            }
                            _ => {}
                        },
                    },
                    Form::Atom(Atom::Const(c)) => {
                        let sym = c.symbol();
                        if !self.seen_atoms.insert(sym) {
                            continue;
                        }
                        match self.model.bodies().open(Valued::Const(c)) {
                            Ok(Some(opened)) => self.visit_terms(vec![opened.root()])?,
                            Ok(None) => {
                                self.model.check_not_broken(sym)?;
                                self.open.insert(Holder::Decl(sym));
                            }
                            Err(why) => return Err(QueryErr::Error(why.clone())),
                        }
                    }
                    Form::Atom(Atom::Value(v)) => {
                        let sym = v.symbol();
                        if !self.seen_atoms.insert(sym) {
                            continue;
                        }
                        match self.model.bodies().open(Valued::Line(v)) {
                            Ok(Some(opened)) => self.visit_terms(vec![opened.root()])?,
                            Ok(None) => self.model.check_not_broken(sym)?,
                            Err(why) => return Err(QueryErr::Error(why.clone())),
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

struct HoldWalk<'m> {
    model: &'m Modelled,
    seen: BTreeSet<TyId>,
    seen_records: BTreeSet<RecordId>,
    seen_enums: BTreeSet<EnumId>,
    found: BTreeSet<Holder>,
}

impl<'m> HoldWalk<'m> {
    fn new(model: &'m Modelled) -> Self {
        HoldWalk {
            model,
            seen: BTreeSet::new(),
            seen_records: BTreeSet::new(),
            seen_enums: BTreeSet::new(),
            found: BTreeSet::new(),
        }
    }

    fn ty(&mut self, ty: TyId) -> Result<(), QueryErr> {
        if !self.seen.insert(ty) {
            return Ok(());
        }
        let signed = self.model.signed();
        let types = signed.types();
        let bare = types.unrefined(ty);
        match types.kind(bare) {
            TyForm::Error(why) => return Err(QueryErr::Error(why.0.clone())),
            TyForm::Record(form) => {
                for &arg in &form.args {
                    self.ty(arg)?;
                }
                return self.record(form.of);
            }
            TyForm::Enum(form) => {
                for &arg in &form.args {
                    self.ty(arg)?;
                }
                return self.enumeration(form.of);
            }
            TyForm::Arm(arm) => return self.variant(arm.0),
            _ => {}
        }
        let holds = signed.holds(ty);
        for of in holds.records {
            self.record(of)?;
        }
        for of in holds.enums {
            self.enumeration(of)?;
        }
        for part in holds.parts {
            self.ty(part)?;
        }
        for of in holds.interfaces {
            self.interface(of)?;
        }
        Ok(())
    }

    fn interface(&mut self, of: InterfaceId) -> Result<(), QueryErr> {
        let sigs = self.model.signed().sigs();
        for provision in self.model.signed().shapes().provisions_of(of) {
            let sig = sigs
                .of(provision)
                .map_err(|why| QueryErr::Error(why.clone()))?;
            self.ty(sig.provider)?;
        }
        Ok(())
    }

    fn record(&mut self, of: RecordId) -> Result<(), QueryErr> {
        self.found.insert(Holder::Decl(of.symbol()));
        if !self.seen_records.insert(of) {
            return Ok(());
        }
        let layout = match LaidOut::found(self.model.signed().names().layouts(), of) {
            Some(Ok(layout)) => layout,
            Some(Err(why)) => return Err(QueryErr::Error(why.clone())),
            None => return Err(QueryErr::Model(of.symbol())),
        };
        let fields: Vec<FieldId> = layout.members().iter().map(|m| m.member).collect();
        for field in fields {
            self.found.insert(Holder::Decl(field.symbol()));
            let ty = *self
                .model
                .signed()
                .sigs()
                .of(field)
                .map_err(|why| QueryErr::Error(why.clone()))?;
            self.ty(ty)?;
        }
        Ok(())
    }

    fn enumeration(&mut self, of: EnumId) -> Result<(), QueryErr> {
        if !self.seen_enums.insert(of) {
            return Ok(());
        }
        let variants = self.model.signed().names().symbols().variants(of).to_vec();
        for variant in variants {
            self.variant(variant)?;
        }
        Ok(())
    }

    fn variant(&mut self, variant: VariantId) -> Result<(), QueryErr> {
        let fields = self
            .model
            .signed()
            .sigs()
            .payload(variant)
            .map_err(|why| QueryErr::Error(why.clone()))?;
        for (field, ty) in fields {
            self.found.insert(Holder::Decl(field.symbol()));
            self.ty(ty)?;
        }
        Ok(())
    }
}
