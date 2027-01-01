//! General design-query functions over [`Modelled`] and break-node formatting.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText, Name};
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

use super::effects::{CallSite, Footprint};
use super::flow::HasFlows as _;
use super::handles::StepRef;
use super::place::{Place, Reach};
use super::value::ModelValue;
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

impl From<&Reported> for QueryErr {
    fn from(why: &Reported) -> Self {
        Self::Error(why.clone())
    }
}

fn collect_sites(
    sites: impl IntoIterator<Item = CallSite>,
    err: Sym,
) -> Result<Vec<Holder>, QueryErr> {
    let mut out = Vec::new();
    for site in sites {
        match site.call() {
            Some(found) if found.callee.makes_step() => out.push(Holder::Decl(found.callee.symbol())),
            Some(_) => {}
            None if site.is_unwind() => {}
            None => return Err(QueryErr::Model(err)),
        }
    }
    Ok(out)
}

fn has_undecided(terms: &[TermRef<'_>]) -> bool {
    terms
        .iter()
        .flat_map(|t| t.descendants())
        .any(|t| matches!(t.form(), Form::Undecided(_)))
}

impl Modelled {
    /// The immediate enclosing declaration of `node`: for a machine `of c`,
    /// `c`; otherwise its parent declaration.
    #[must_use]
    pub fn owner_of(&self, node: Holder) -> Option<Holder> {
        let names = self.signed().names();
        let sym = match node {
            Holder::Decl(sym) => MachineId::of(sym)
                .and_then(|m| names.machine_component(m))
                .map(Sym::from)
                .or_else(|| node.parent(names.symbols())),
            Holder::Line(_) => node.parent(names.symbols()),
        }?;
        Some(Holder::Decl(sym))
    }

    fn is_under(&self, inner: Holder, outer: Holder, stop_at_module: bool) -> bool {
        let mut cur = self.owner_of(inner);
        while let Some(owner) = cur {
            if owner == outer {
                return true;
            }
            if stop_at_module && ModuleId::of_holder(owner).is_some() {
                return false;
            }
            cur = self.owner_of(owner);
        }
        false
    }

    /// Every node inside `container` (without crossing child folders) matching `ty`.
    ///
    /// # Errors
    /// `ty` is not a `KIND[...]` or `NAME[...]` reference type.
    pub fn inside(&self, container: Holder, ty: TyId) -> Result<BTreeSet<Holder>, QueryErr> {
        let signed = self.signed();
        let (types, names) = (signed.types(), signed.names());
        let symbols = names.symbols();
        let TyForm::Ref(form) = types.kind(types.unrefined(ty)) else {
            return Err(QueryErr::Invalid);
        };
        if !matches!(form, RefTy::Kind(_) | RefTy::Name(NameTarget::Values(_))) {
            return Err(QueryErr::Invalid);
        }
        let matches = |holder: Holder| match form {
            RefTy::Kind(kinds) => holder.kind().is_some_and(|k| kinds.contains(&k)),
            RefTy::Name(NameTarget::Values(records)) => {
                let Some(declared) = holder
                    .declaration()
                    .and_then(|sym| signed.declared_ty(sym))
                    .and_then(|t| types.ty(t).laid_out_by())
                else {
                    return false;
                };
                let layouts = names.layouts();
                records.iter().any(|&rec| {
                    declared == rec
                        || matches!(LaidOut::found(layouts, declared), Some(Ok(l)) if l.taken(rec).next().is_some())
                })
            }
            _ => false,
        };
        let mut out = BTreeSet::new();
        let mut consider = |h: Holder| {
            if matches(h) && self.is_under(h, container, true) {
                out.insert(h);
            }
        };
        if container.declaration().is_none_or(|s| symbols.is_design(s)) {
            symbols.design_ids().for_each(|s| consider(Holder::Decl(s)));
            symbols.lines().for_each(|l| consider(Holder::Line(l)));
        } else {
            symbols.every_id().for_each(|s| consider(Holder::Decl(s)));
            symbols.all_lines().for_each(|l| consider(Holder::Line(l)));
        }
        Ok(out)
    }

    /// Folders and `extra.*` modules imported by `node`.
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

    /// Transition cases of a machine, or transition cases plus served-op rules of a component.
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
            if parts.doer().is_none()
                && symbols.component_of(rule) == Some(component)
                && parts.ops().any(|op| self.flows().served_in(op, component))
            {
                out.insert(Holder::Decl(rule.symbol()));
            }
        }
        Ok(out)
    }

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
                collect_sites(
                    step.step.calls.iter().map(|c| c.site()),
                    step.machine.of.machine.symbol(),
                )
            }
            Holder::Decl(sym) => {
                if let Some(rule) = RuleId::of(sym) {
                    return self.rule_calls(rule);
                }
                if let Some(effect) = EffectId::of(sym) {
                    return self.doer_calls(Doer::Effect(effect));
                }
                if let Some((doer, callable)) = MethodId::of(sym)
                    .map(|m| (Doer::Method(m), Callable::Method(m)))
                    .or_else(|| AnswerId::of(sym).map(|a| (Doer::Answer(a), Callable::Answer(a))))
                {
                    return if self.try_signature(Callee::from(doer)).is_some() {
                        self.doer_calls(doer)
                    } else {
                        self.bodies().open(callable)?;
                        self.check_not_broken(sym)?;
                        Ok(Vec::new())
                    };
                }
                if let Some(op) = OpId::of(sym) {
                    if !self.signed().sigs().of(op)?.made() {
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
        let opened = viewed.opened()?;
        let mut out = Vec::new();
        for term in opened.when().into_iter().chain([opened.then()]) {
            let (calls, _) = term.step_effects(self.signed());
            out.extend(calls.into_iter().map(|c| Holder::Decl(c.callee.symbol())));
        }
        Ok(out)
    }

    fn doer_calls(&self, doer: Doer) -> Result<Vec<Holder>, QueryErr> {
        self.bodies().open(doer)?;
        let callee = Callee::from(doer);
        let fp = self.footprint(callee);
        if fp.lists_calls() {
            return collect_sites(fp.does().iter().copied(), doer.symbol());
        }
        let mut out = Vec::new();
        for rule in self.stated_of(callee) {
            out.extend(self.rule_calls(rule)?);
        }
        Ok(out)
    }

    /// Places read by `node`.
    ///
    /// # Errors
    /// `node` is not a readable kind, its body failed, or its read reach is open.
    pub fn reads_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        self.reach_of(node, false)
    }

    /// Places written by `node`.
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
                if !writes {
                    step.step.guard.as_ref()?;
                }
                self.reach_nodes(if writes { &step.step.writes } else { &step.step.reads })
            }
            Holder::Decl(sym) => {
                if let Some(rule) = RuleId::of(sym) {
                    let Some(viewed) = self.bodies().view(rule) else {
                        self.check_not_broken(sym)?;
                        return Ok(BTreeSet::new());
                    };
                    viewed.opened()?;
                    let parts = &viewed.parts().parts;
                    let owner = viewed.built().owner();
                    let doer = parts
                        .machine()
                        .map_or_else(Place::doer, |m| Place::instance(self, m));
                    let terms: Vec<_> = parts.when.into_iter().chain([parts.then]).collect();
                    let reach = if writes {
                        let mut r = self
                            .model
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
                self.reach_nodes(if writes { fp.writes() } else { fp.reads() })
            }
        }
    }

    fn callee_footprint(&self, sym: Sym, writes: bool) -> Result<&Footprint, QueryErr> {
        if let Some(effect) = EffectId::of(sym) {
            return Ok(self.footprint(Callee::from(Doer::Effect(effect))));
        }
        if let Some(function) = FnId::of(sym) {
            return (!writes)
                .then(|| self.footprint(Callee::Fn(function)))
                .ok_or(QueryErr::Invalid);
        }
        if let Some(m) = MethodId::of(sym) {
            return self
                .try_signature(Callee::from(Doer::Method(m)))
                .or_else(|| self.try_signature(Callee::Method(m)))
                .ok_or(QueryErr::Model(sym));
        }
        if let Some(a) = AnswerId::of(sym) {
            return self
                .try_signature(Callee::from(Doer::Answer(a)))
                .or_else(|| self.try_signature(Callee::Provided(Provided::Answer(a))))
                .ok_or(QueryErr::Model(sym));
        }
        if let Some(op) = OpId::of(sym) {
            self.signed().sigs().of(op)?;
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
                .filter_map(|p| p.root().node_sym().map(Holder::Decl))
                .collect());
        }
        Err(match reach.everything_why().map(|w| w.origin()) {
            Some(Ok((sym, true))) => self.failure_of(sym).map_or(QueryErr::Model(sym), QueryErr::Error),
            Some(Ok((sym, false))) => QueryErr::Model(sym),
            Some(Err(at)) => QueryErr::At(at),
            None => QueryErr::Invalid,
        })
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
        step.step.to.as_ref()?;
        step.machine.of.line.terminal.as_ref()?;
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
        MethodId::of(sym).map(|_| BTreeSet::new()).ok_or(QueryErr::Invalid)
    }

    /// Open functions, ops, consts, and rules-in-words that `node` rests on at any depth.
    ///
    /// # Errors
    /// `node` is not a rule, function, or op, or a reached body failed to elaborate.
    pub fn open_in(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let (sigs, bodies) = (self.signed().sigs(), self.bodies());
        let (mut open, mut seen_calls, mut seen_atoms) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let (mut call_queue, mut term_queue) = (Vec::new(), Vec::new());
        if let Some(rule) = RuleId::of(sym) {
            let Some(viewed) = bodies.view(rule) else {
                self.check_not_broken(sym)?;
                open.insert(Holder::Decl(sym));
                return Ok(open);
            };
            let opened = viewed.opened()?;
            let parts = &viewed.parts().parts;
            call_queue.extend(parts.callable());
            open.extend(parts.doer().map(|d| Holder::Decl(d.symbol())));
            open.extend(parts.ops().map(|op| Holder::Decl(op.symbol())));
            let roots: Vec<_> = opened.when().into_iter().chain([opened.then()]).collect();
            if has_undecided(&roots) {
                open.insert(Holder::Decl(sym));
            }
            term_queue.extend(roots);
        } else if let Some(c) =
            FnId::of(sym).map(Callable::Fn).or_else(|| MethodId::of(sym).map(Callable::Method))
        {
            call_queue.push(c);
        } else if let Some(op) = OpId::of(sym) {
            sigs.of(op)?;
            open.insert(Holder::Decl(sym));
            return Ok(open);
        } else {
            return Err(QueryErr::Invalid);
        }
        loop {
            while let Some(c) = call_queue.pop() {
                if !seen_calls.insert(c)
                    || matches!(c, Callable::Fn(f) if self.vocab().computes(f))
                {
                    continue;
                }
                let Some(viewed) = bodies.view(c) else {
                    self.check_not_broken(c.symbol())?;
                    if !bodies.frame_writes(c) {
                        open.insert(Holder::Decl(c.symbol()));
                    }
                    continue;
                };
                let roots: Vec<_> = viewed.opened()?.roots().collect();
                if has_undecided(&roots) {
                    open.insert(Holder::Decl(c.symbol()));
                }
                term_queue.extend(roots);
            }
            let Some(root) = term_queue.pop() else {
                return Ok(open);
            };
            for term in root.descendants() {
                match term.form() {
                    Form::Call(callee, _, _) => match callee.read_by(sigs) {
                        Some(ReadBy::Fn(f)) => call_queue.push(Callable::Fn(f)),
                        Some(ReadBy::Method(m)) => call_queue.push(Callable::Method(m)),
                        Some(ReadBy::Answer(a)) => call_queue.push(Callable::Answer(a)),
                        Some(ReadBy::Op(op)) => {
                            open.insert(Holder::Decl(op.symbol()));
                        }
                        None => match callee {
                            Callee::Made(StepMade::Op(op)) => {
                                open.insert(Holder::Decl(op.symbol()));
                            }
                            Callee::Made(StepMade::Effect(e))
                                if !self.footprint(callee).lists_calls() =>
                            {
                                open.insert(Holder::Decl(e.symbol()));
                            }
                            _ => {}
                        },
                    },
                    Form::Atom(Atom::Const(c)) if seen_atoms.insert(c.symbol()) => {
                        match bodies.open(Valued::Const(c))? {
                            Some(opened) => term_queue.push(opened.root()),
                            None => {
                                self.check_not_broken(c.symbol())?;
                                open.insert(Holder::Decl(c.symbol()));
                            }
                        }
                    }
                    Form::Atom(Atom::Value(v)) if seen_atoms.insert(v.symbol()) => {
                        match bodies.open(Valued::Line(v))? {
                            Some(opened) => term_queue.push(opened.root()),
                            None => self.check_not_broken(v.symbol())?,
                        }
                    }
                    _ => {}
                }
            }
        }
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
        let mut walk = HoldWalk::default();
        for item in line.items() {
            match item.id() {
                FlowItem::Op(op) => {
                    let sig = self.signed().sigs().of(op)?;
                    if back {
                        if let Some(res) = sig.result {
                            walk.ty(self, res.ty)?;
                        }
                    } else {
                        for input in &sig.inputs {
                            walk.ty(self, input.value.ty)?;
                        }
                    }
                }
                FlowItem::Event(v) if !back => walk.variant(self, v)?,
                FlowItem::Data(r) if !back => walk.record(self, r)?,
                FlowItem::Event(_) | FlowItem::Data(_) => {}
            }
        }
        Ok(walk.found)
    }

    /// Records and fields held at any depth in `node` (including `node` if record or field).
    ///
    /// # Errors
    /// `node` is not a type/field/variant/interface declaration, or a layout/signature failed.
    pub fn held_in(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let mut walk = HoldWalk::default();
        if let Some(r) = RecordId::of(sym) {
            walk.record(self, r)?;
        } else if let Some(e) = EnumId::of(sym) {
            walk.enumeration(self, e)?;
        } else if let Some(f) = FieldId::of(sym) {
            walk.found.insert(Holder::Decl(sym));
            walk.ty(self, *self.signed().sigs().of(f)?)?;
        } else if let Some(v) = VariantId::of(sym) {
            walk.variant(self, v)?;
        } else if let Some(a) = AliasId::of(sym) {
            walk.ty(self, *self.signed().sigs().of(a)?)?;
        } else if let Some(i) = InterfaceId::of(sym) {
            walk.interface(self, i)?;
        } else {
            return Err(QueryErr::Invalid);
        }
        Ok(walk.found)
    }

    /// Formats a node value as the design names it: declarations by full path,
    /// transitions and flows by their source line.
    #[must_use]
    pub fn format_holder(&self, holder: Holder) -> CitedText<Cited> {
        let names = self.signed().names();
        let (symbols, files) = (names.symbols(), names.files());
        match holder {
            Holder::Decl(sym) => CitedText::new().cite(symbols.path(sym)),
            Holder::Line(line) => {
                let text = match line {
                    LineAt::Transition(at) => files.node(at).and_then(|n| n.line_text(None)),
                    LineAt::Case(at, nth) => files.node(at).and_then(|n| n.line_text(Some(nth))),
                    LineAt::Flow(at) => files.node(at).and_then(|n| n.line_text()),
                };
                text.map_or_else(
                    || holder.as_value(symbols),
                    |t| CitedText::new().text("`").text(&t).text("`"),
                )
            }
        }
    }

    /// Picks the design node where a model-rule break or undecided finding
    /// stands: the first bound design node, advancing to any later bound design
    /// node strictly contained inside the current one.
    #[must_use]
    pub fn place_model_bindings(&self, bindings: &[(Name, ModelValue<'_>)]) -> Option<NodeRef> {
        let mut best: Option<(Holder, NodeRef)> = None;
        for (_, value) in bindings {
            let fair_value::EvalValue::Node(holder) = *value.raw() else {
                continue;
            };
            let Some(node) = self.holder_design_node(holder) else {
                continue;
            };
            if best.is_none_or(|(cur, _)| self.is_under(holder, cur, false)) {
                best = Some((holder, node));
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
            Holder::Decl(sym) if symbols.is_design(sym) => {
                if let Some(at) = symbols
                    .node(sym)
                    .or_else(|| FieldId::of(sym).map(|f| NodeRef::from(symbols.at(f).name)))
                    .or_else(|| VariantId::of(sym).map(|v| NodeRef::from(symbols.at(v))))
                {
                    return (!at.file.is_std()).then_some(at);
                }
                let folder = names.folder_of(ModuleId::of(sym)?)?;
                names
                    .files()
                    .parsed()
                    .sources()
                    .find(|(_, src)| src.folder() == &folder)
                    .and_then(|(_, src)| src.file().first_node())
            }
            Holder::Decl(_) => None,
        }
    }

    fn step_of_line(&self, line: LineAt) -> Result<StepRef<'_>, QueryErr> {
        let (trans, nth) = match line {
            LineAt::Transition(t) => (t, 0),
            LineAt::Case(t, n) => (t, n),
            LineAt::Flow(_) => return Err(QueryErr::Invalid),
        };
        let machine = Holder::Line(line)
            .parent(self.signed().names().symbols())
            .and_then(MachineId::of)
            .ok_or(QueryErr::Invalid)?;
        let model = match self.machine(machine) {
            Some(Ok(model)) => model,
            Some(Err(why)) => return Err(why.into()),
            None => return Err(QueryErr::Model(machine.symbol())),
        };
        let target = NodeRef::from(trans);
        for id in model.of.steps.ids() {
            let step = model.of.steps.get(id);
            if step.line.as_ref().is_some_and(|c| c.step.0 == target)
                && step.by.as_case() == Some(nth)
            {
                return Ok(StepRef { machine: model, id, step });
            }
        }
        Err(QueryErr::Model(machine.symbol()))
    }

    fn check_not_broken(&self, sym: Sym) -> Result<(), QueryErr> {
        match self.signed().names().symbols().broken(sym) {
            Some(why) => Err(why.into()),
            None => Ok(()),
        }
    }

    fn failure_of(&self, sym: Sym) -> Option<Reported> {
        let bodies = self.bodies();
        self.signed()
            .names()
            .symbols()
            .broken(sym)
            .or_else(|| RuleId::of(sym).and_then(|r| bodies.failure(r)))
            .or_else(|| Callable::of(sym).and_then(|c| bodies.failure(c)))
            .or_else(|| Doer::of(sym).and_then(|d| bodies.failure(d)))
            .or_else(|| MachineId::of(sym).and_then(|m| self.machine(m)?.err()))
            .cloned()
    }
}

#[derive(Default)]
struct HoldWalk {
    seen: BTreeSet<TyId>,
    seen_records: BTreeSet<RecordId>,
    seen_enums: BTreeSet<EnumId>,
    found: BTreeSet<Holder>,
}

impl HoldWalk {
    fn ty(&mut self, model: &Modelled, ty: TyId) -> Result<(), QueryErr> {
        if !self.seen.insert(ty) {
            return Ok(());
        }
        let signed = model.signed();
        let types = signed.types();
        match types.kind(types.unrefined(ty)) {
            TyForm::Error(why) => return Err((&why.0).into()),
            TyForm::Record(form) => {
                for &arg in &form.args {
                    self.ty(model, arg)?;
                }
                return self.record(model, form.of);
            }
            TyForm::Enum(form) => {
                for &arg in &form.args {
                    self.ty(model, arg)?;
                }
                return self.enumeration(model, form.of);
            }
            TyForm::Arm(arm) => return self.variant(model, arm.0),
            _ => {}
        }
        let holds = signed.holds(ty);
        for of in holds.records {
            self.record(model, of)?;
        }
        for of in holds.enums {
            self.enumeration(model, of)?;
        }
        for part in holds.parts {
            self.ty(model, part)?;
        }
        for of in holds.interfaces {
            self.interface(model, of)?;
        }
        Ok(())
    }

    fn interface(&mut self, model: &Modelled, of: InterfaceId) -> Result<(), QueryErr> {
        for p in model.signed().shapes().provisions_of(of) {
            self.ty(model, model.signed().sigs().of(p)?.provider)?;
        }
        Ok(())
    }

    fn record(&mut self, model: &Modelled, of: RecordId) -> Result<(), QueryErr> {
        self.found.insert(Holder::Decl(of.symbol()));
        if !self.seen_records.insert(of) {
            return Ok(());
        }
        let layout = match LaidOut::found(model.signed().names().layouts(), of) {
            Some(Ok(layout)) => layout,
            Some(Err(why)) => return Err(why.into()),
            None => return Err(QueryErr::Model(of.symbol())),
        };
        for m in layout.members() {
            self.found.insert(Holder::Decl(m.member.symbol()));
            self.ty(model, *model.signed().sigs().of(m.member)?)?;
        }
        Ok(())
    }

    fn enumeration(&mut self, model: &Modelled, of: EnumId) -> Result<(), QueryErr> {
        if self.seen_enums.insert(of) {
            for variant in model.signed().names().symbols().variants(of) {
                self.variant(model, *variant)?;
            }
        }
        Ok(())
    }

    fn variant(&mut self, model: &Modelled, variant: VariantId) -> Result<(), QueryErr> {
        for (field, ty) in model.signed().sigs().payload(variant)? {
            self.found.insert(Holder::Decl(field.symbol()));
            self.ty(model, ty)?;
        }
        Ok(())
    }
}
