//! General design-query functions over [`Modelled`] and break-node formatting.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText, Name};
use fair_lang_base::Reported;
use fair_names::layout::{LaidOut, Unlaid};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    AliasId, AnswerId, Callable, ComponentId, Doer, EffectId, EnumId, FieldId, FnId, Group as _,
    Holder, InterfaceId, LineAt, MachineId, MethodId, ModuleId, OfHolder as _, OpId, RecordId,
    RuleId, Sym, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{Atom, Callee, Form, Provided, ReadBy, StepMade, TermRef};
use fair_types::kind::{NameTarget, RefTy, TyForm, TyId};
use fair_value::EvalValue;

use super::effects::{CallSite, Footprint};
use super::flow::HasFlows as _;
use super::handles::StepRef;
use super::place::{Place, QueryRoot, Reach};
use super::value::ModelValue;
use super::{HasMachines as _, Modelled, machine};
use crate::flow::FlowItem;
use crate::form::occasion::Occasion;
use crate::form::{BodyKey, StepLine, Valued};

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

fn has_hole(term: TermRef<'_>) -> bool {
    term.descendants()
        .into_iter()
        .any(|t| matches!(t.form(), Form::Undecided(_)))
}

fn collect_sites(
    sites: impl IntoIterator<Item = CallSite>,
    err: Sym,
) -> Result<Vec<Holder>, QueryErr> {
    let mut out = Vec::new();
    for site in sites {
        match site.call() {
            Some(c) if c.callee.makes_step() => out.push(Holder::Decl(c.callee.symbol())),
            Some(_) => {}
            None if site.is_unwind() => {}
            None => return Err(QueryErr::Model(err)),
        }
    }
    Ok(out)
}

impl Modelled {
    /// Immediate enclosing declaration of `node` (`c` for a machine `of c`, else parent).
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

    /// Folder in which `node` is declared, or `node` itself when it is a folder.
    ///
    /// # Errors
    /// `node` has no enclosing folder.
    pub fn folder_of(&self, node: Holder) -> Result<Holder, QueryErr> {
        let symbols = self.signed().names().symbols();
        let sym = match node {
            Holder::Decl(sym) => sym,
            Holder::Line(_) => node.parent(symbols).ok_or(QueryErr::Invalid)?,
        };
        Ok(Holder::Decl(symbols.module_of(sym)))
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

    /// Every node inside `container` (not crossing child folders) matching `ty`.
    ///
    /// # Errors
    /// `ty` is not a `KIND[...]` or `NAME[...]` reference type.
    pub fn inside(&self, container: Holder, ty: TyId) -> Result<BTreeSet<Holder>, QueryErr> {
        let signed = self.signed();
        let bare = signed.types().unrefined(ty);
        if !matches!(
            signed.types().kind(bare),
            TyForm::Ref(RefTy::Kind(_) | RefTy::Name(NameTarget::Values(_)))
        ) {
            return Err(QueryErr::Invalid);
        }
        let symbols = signed.names().symbols();
        let mut out = BTreeSet::new();
        let mut consider = |h: Holder| {
            if EvalValue::Node(h).is_of(signed, bare) == Ok(true)
                && self.is_under(h, container, true)
            {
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
        let imported = self.signed().names().imported_modules(module);
        Ok(imported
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
        let steps_of_machine = |m: MachineId| {
            let target = m.symbol();
            symbols.lines().filter_map(move |line| {
                let h = Holder::Line(line);
                (matches!(line, LineAt::Transition(_) | LineAt::Case(..))
                    && h.parent(symbols) == Some(target))
                .then_some(h)
            })
        };
        if let Some(m) = MachineId::of(sym) {
            return Ok(steps_of_machine(m).collect());
        }
        let component = ComponentId::of(sym).ok_or(QueryErr::Invalid)?;
        let mut out: BTreeSet<_> = self
            .flows()
            .component(component)
            .into_iter()
            .flat_map(|c| c.machines.iter().copied())
            .flat_map(steps_of_machine)
            .collect();
        let carried_to = |op: OpId| {
            self.flows().served_in(op, component)
                || self.lines().any(|line| {
                    line.to().sym() == component.symbol()
                        && line.items().any(|it| it.id() == FlowItem::Op(op))
                })
        };
        for (rule, viewed) in self.bodies().every::<RuleId>() {
            let parts = &viewed.parts().parts;
            if parts.doer().is_none()
                && symbols.component_of(rule).is_none_or(|c| c == component)
                && parts.ops().any(carried_to)
            {
                out.insert(Holder::Decl(rule.symbol()));
            }
        }
        Ok(out)
    }

    /// Events or ops taken by the transition case or rule `node`.
    ///
    /// # Errors
    /// `node` is neither a transition case nor a rule, or its events or body failed.
    pub fn takes_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = match node {
            Holder::Line(line) => {
                let step = self.step_of_line(line)?;
                step.on_events()?;
                return Ok(step.events().map(|ev| Holder::Decl(ev.sym())).collect());
            }
            Holder::Decl(sym) => sym,
        };
        let rule = RuleId::of(sym).ok_or(QueryErr::Invalid)?;
        let Some(viewed) = self.bodies().view(rule) else {
            self.check_not_broken(sym)?;
            return Ok(BTreeSet::new());
        };
        viewed.opened()?;
        let names = self.signed().names();
        let mut out = BTreeSet::new();
        for on in &viewed.parts().parts.on {
            match on.occasion {
                Occasion::Op(op) => {
                    out.insert(Holder::Decl(op.symbol()));
                }
                Occasion::Event(variant) => {
                    out.insert(Holder::Decl(variant.symbol()));
                }
                Occasion::Events(subset) => {
                    let (_, held) = match names.layouts().held(names.symbols(), subset) {
                        Ok(held) => held,
                        Err(Unlaid::Broken(why)) => return Err(QueryErr::Error(why)),
                        Err(Unlaid::Missing(_)) => return Err(QueryErr::Model(subset.symbol())),
                    };
                    for &variant in held {
                        out.insert(Holder::Decl(variant.symbol()));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Step-making callees called by `node`, in order.
    ///
    /// # Errors
    /// `node` is not a callable/step kind, or its body or machine model failed.
    pub fn calls_of(&self, node: Holder) -> Result<Vec<Holder>, QueryErr> {
        let sym = match node {
            Holder::Line(line) => {
                let step = self.step_of_line(line)?;
                step.step.guard.as_ref()?;
                let sites = step.step.calls.iter().map(super::effects::CallReach::site);
                return collect_sites(sites, step.machine.of.machine.symbol());
            }
            Holder::Decl(sym) => sym,
        };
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
            if self.try_signature(Callee::from(doer)).is_some() {
                return self.doer_calls(doer);
            }
            self.bodies().open(callable)?;
            self.check_not_broken(sym)?;
            return Ok(Vec::new());
        }
        let op = OpId::of(sym).ok_or(QueryErr::Invalid)?;
        if !self.signed().sigs().of(op)?.made() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for (rule, _) in self.promised(ReadBy::Op(op)) {
            out.extend(self.rule_calls(rule)?);
        }
        Ok(out)
    }

    fn rule_calls(&self, rule: RuleId) -> Result<Vec<Holder>, QueryErr> {
        let Some(viewed) = self.bodies().view(rule) else {
            self.check_not_broken(rule.symbol())?;
            return Ok(Vec::new());
        };
        viewed.opened()?;
        let calls = self.calls_named(viewed);
        Ok(calls.map(|c| Holder::Decl(c.callee.symbol())).collect())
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

    /// Record holding the state of the machine `node`, where its state is a field of a record.
    ///
    /// # Errors
    /// `node` is not a machine, or its machine model failed.
    pub fn runs_over(&self, node: Holder) -> Result<Option<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let machine = MachineId::of(sym).ok_or(QueryErr::Invalid)?;
        let Some(model) = self.machine(machine) else {
            return Ok(None);
        };
        let model = model?;
        Ok(model.state_record().map(|r| Holder::Decl(r.sym())))
    }

    /// Places read (`writes == false`) or written (`writes == true`) by `node`.
    ///
    /// # Errors
    /// `node` is not a readable/writable kind, its body failed, or its reach is open.
    pub fn reach_of(&self, node: Holder, writes: bool) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = match node {
            Holder::Line(line) => {
                let step = self.step_of_line(line)?;
                if !writes {
                    step.step.guard.as_ref()?;
                }
                let reach = if writes {
                    &step.step.writes
                } else {
                    &step.step.reads
                };
                return self.reach_nodes(reach, step.machine.of.machine.symbol());
            }
            Holder::Decl(sym) => sym,
        };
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
                self.model
                    .effects
                    .reads(self, viewed, (owner, &doer), &terms)
            };
            return self.reach_nodes(&reach, sym);
        }
        let fp = self.callee_footprint(sym, writes)?;
        self.reach_nodes(if writes { fp.writes() } else { fp.reads() }, sym)
    }

    fn callee_footprint(&self, sym: Sym, writes: bool) -> Result<&Footprint, QueryErr> {
        if let Some(e) = EffectId::of(sym) {
            return Ok(self.footprint(Callee::from(Doer::Effect(e))));
        }
        if let Some(f) = FnId::of(sym) {
            return (!writes)
                .then(|| self.footprint(Callee::Fn(f)))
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
        let op = OpId::of(sym).ok_or(QueryErr::Invalid)?;
        self.signed().sigs().of(op)?;
        self.try_signature(Callee::Made(StepMade::Op(op)))
            .or_else(|| {
                self.try_signature(Callee::Made(StepMade::Provided(Provided::Contract(op))))
            })
            .or_else(|| self.try_signature(Callee::Provided(Provided::Contract(op))))
            .ok_or(QueryErr::Model(sym))
    }

    fn reach_nodes(&self, reach: &Reach, owner: Sym) -> Result<BTreeSet<Holder>, QueryErr> {
        let Some(places) = reach.places() else {
            return Err(
                match reach.everything_why().map(super::place::ReachesAll::origin) {
                    Some(Ok((sym, true))) => self
                        .failure_of(sym)
                        .map_or(QueryErr::Model(sym), QueryErr::Error),
                    Some(Ok((sym, false))) => QueryErr::Model(sym),
                    Some(Err(at)) => QueryErr::At(at),
                    None => QueryErr::Invalid,
                },
            );
        };
        let mut out = BTreeSet::new();
        for place in places {
            let sym = match place.root().query_root() {
                QueryRoot::Sym(sym) => sym,
                QueryRoot::Instance(Some(m)) => {
                    let sig = self.signed().sigs().of(m)?;
                    let sp = sig
                        .each
                        .as_ref()
                        .map(|(sp, _)| *sp)
                        .or_else(|| sig.line.as_ref().ok().and_then(|l| l.root));
                    match sp {
                        Some(StatePlace::Var(v)) => v.symbol(),
                        Some(StatePlace::Store(v)) => v.symbol(),
                        Some(StatePlace::Instance(id)) => id.symbol(),
                        None => m.symbol(),
                    }
                }
                QueryRoot::Param(p) => return Err(QueryErr::Model(p.symbol())),
                QueryRoot::Instance(None) | QueryRoot::CallLocal => {
                    return Err(QueryErr::Model(owner));
                }
            };
            out.insert(Holder::Decl(sym));
        }
        Ok(out)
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
        MethodId::of(sym)
            .map(|_| BTreeSet::new())
            .ok_or(QueryErr::Invalid)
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
                return Ok(BTreeSet::from([Holder::Decl(sym)]));
            };
            let opened = viewed.opened()?;
            let parts = &viewed.parts().parts;
            call_queue.extend(parts.callable());
            open.extend(parts.doer().map(|d| Holder::Decl(d.symbol())));
            open.extend(parts.ops().map(|op| Holder::Decl(op.symbol())));
            term_queue.extend(opened.when().into_iter().chain([opened.then()]));
            if term_queue.iter().copied().any(has_hole) {
                open.insert(Holder::Decl(sym));
            }
        } else if let Some(c) = Callable::of(sym).filter(|c| !matches!(c, Callable::Answer(_))) {
            call_queue.push(c);
        } else if let Some(op) = OpId::of(sym) {
            sigs.of(op)?;
            return Ok(BTreeSet::from([Holder::Decl(sym)]));
        } else {
            return Err(QueryErr::Invalid);
        }
        loop {
            while let Some(c) = call_queue.pop() {
                if !seen_calls.insert(c) || matches!(c, Callable::Fn(f) if self.vocab().computes(f))
                {
                    continue;
                }
                if let Some(viewed) = bodies.view(c) {
                    term_queue.extend(viewed.opened()?.roots());
                } else {
                    self.check_not_broken(c.symbol())?;
                }
                if self.is_open(c) {
                    open.insert(Holder::Decl(c.symbol()));
                }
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
                        None if matches!(callee, Callee::Made(StepMade::Op(_)))
                            || matches!(callee, Callee::Made(StepMade::Effect(_)))
                                && !self.footprint(callee).lists_calls() =>
                        {
                            open.insert(Holder::Decl(callee.symbol()));
                        }
                        None => {}
                    },
                    Form::Atom(atom @ (Atom::Const(_) | Atom::Value(_))) => {
                        let (asym, valued, is_const) = match atom {
                            Atom::Const(c) => (c.symbol(), Valued::Const(c), true),
                            Atom::Value(v) => (v.symbol(), Valued::Line(v), false),
                        };
                        if !seen_atoms.insert(asym) {
                            continue;
                        }
                        if let Some(opened) = bodies.open(valued)? {
                            if is_const && has_hole(opened.root()) {
                                open.insert(Holder::Decl(asym));
                            }
                            term_queue.push(opened.root());
                        } else {
                            self.check_not_broken(asym)?;
                            if is_const {
                                open.insert(Holder::Decl(asym));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Records and fields carried forward (`back == false`) or answered back (`back == true`).
    ///
    /// # Errors
    /// `node` is not a flow, or an item's type/layout failed.
    pub fn carried(&self, node: Holder, back: bool) -> Result<BTreeSet<Holder>, QueryErr> {
        let line = self.line_of(node).ok_or(QueryErr::Invalid)?;
        let mut walk = HoldWalk::default();
        for item in line.items() {
            match item.id() {
                FlowItem::Op(op) => {
                    let sig = self.signed().sigs().of(op)?;
                    let tys: Vec<_> = if back {
                        sig.result.into_iter().map(|r| r.ty).collect()
                    } else {
                        sig.inputs.iter().map(|i| i.value.ty).collect()
                    };
                    walk.tys(self, &tys)?;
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

    /// Records held directly as members of a collection field (`list`, `set`, or `map`),
    /// or empty for a non-collection field.
    ///
    /// # Errors
    /// `node` is not a field, or its signature failed to elaborate.
    pub fn elements_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let field = FieldId::of(sym).ok_or(QueryErr::Invalid)?;
        let ty = *self.signed().sigs().of(field)?;
        let types = self.signed().types();
        let records = match types.kind(types.unrefined(ty)) {
            TyForm::Listed(f) => types.records_reached(f.of),
            TyForm::Map(f) => {
                let mut all = types.records_reached(f.key);
                all.extend(types.records_reached(f.value));
                all
            }
            _ => return Ok(BTreeSet::new()),
        };
        Ok(records
            .into_iter()
            .map(|r| Holder::Decl(r.symbol()))
            .collect())
    }

    /// Laid-out fields of a record or variant, in written order.
    ///
    /// # Errors
    /// `node` is neither a record nor a variant, or its layout failed.
    pub fn fields_of(&self, node: Holder) -> Result<Vec<Holder>, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        let layouts = self.signed().names().layouts();
        if let Some(record) = RecordId::of(sym) {
            let Some(laid) = LaidOut::found(layouts, record) else {
                return Ok(Vec::new());
            };
            return Ok(laid
                .as_ref()?
                .members()
                .iter()
                .map(|m| Holder::Decl(m.member.symbol()))
                .collect());
        }
        let variant = VariantId::of(sym).ok_or(QueryErr::Invalid)?;
        let Some(fields) = layouts.payload_fields(variant) else {
            return Ok(Vec::new());
        };
        Ok(fields?.map(|f| Holder::Decl(f.symbol())).collect())
    }

    /// Whether the field `node` declares a default value.
    ///
    /// # Errors
    /// `node` is not a field, or its default expression failed.
    pub fn has_default(&self, node: Holder) -> Result<bool, QueryErr> {
        let field = Sym::of_holder(node)
            .and_then(FieldId::of)
            .ok_or(QueryErr::Invalid)?;
        Ok(self.bodies().open(Valued::Default(field))?.is_some())
    }

    /// The name of declaration `node` as written in the design.
    ///
    /// # Errors
    /// `node` is not a declaration.
    pub fn written_name(&self, node: Holder) -> Result<String, QueryErr> {
        let sym = Sym::of_holder(node).ok_or(QueryErr::Invalid)?;
        Ok(self
            .signed()
            .names()
            .symbols()
            .get(sym)
            .name()
            .as_str()
            .to_owned())
    }

    /// Whether node `a` appears before node `b` in the design.
    #[must_use]
    pub fn precedes(&self, a: Holder, b: Holder) -> bool {
        if a == b {
            return false;
        }
        let key = |h: Holder| {
            let span = self.holder_design_node(h).map(|n| self.span(n));
            (span.map(|s| (s.file(), s.start())), h)
        };
        key(a) < key(b)
    }

    /// Whether `none` is a value of `ty`.
    ///
    /// # Errors
    /// `ty` rests on a type error.
    pub fn is_optional(&self, ty: TyId) -> Result<bool, QueryErr> {
        let ty = self.signed().types().ty(ty);
        if let Some(why) = ty.rests_on() {
            return Err(why.into());
        }
        Ok(ty.holds_none())
    }

    /// Whether `ty` (beside `none` and refinements) is a list or set.
    ///
    /// # Errors
    /// `ty` rests on a type error.
    pub fn is_collection(&self, ty: TyId) -> Result<bool, QueryErr> {
        let ty = self.signed().types().ty(ty);
        if let Some(why) = ty.rests_on() {
            return Err(why.into());
        }
        Ok(ty.without_none().element().is_some())
    }

    /// Whether `ty` (beside `none` and refinements) is a map.
    ///
    /// # Errors
    /// `ty` rests on a type error.
    pub fn is_map(&self, ty: TyId) -> Result<bool, QueryErr> {
        let types = self.signed().types();
        let ty = types.ty(ty);
        if let Some(why) = ty.rests_on() {
            return Err(why.into());
        }
        Ok(matches!(
            types.kind(ty.without_none().unrefined().id()),
            TyForm::Map(_)
        ))
    }

    /// The record that lays out `ty` (beside `none` and refinements), if any.
    ///
    /// # Errors
    /// `ty` rests on a type error.
    pub fn record_of(&self, ty: TyId) -> Result<Option<Holder>, QueryErr> {
        let ty = self.signed().types().ty(ty);
        if let Some(why) = ty.rests_on() {
            return Err(why.into());
        }
        Ok(ty
            .without_none()
            .laid_out_by()
            .map(|r| Holder::Decl(r.symbol())))
    }

    /// Every item (op, event variant, or record) that flow `node` may carry, expanding `etc`.
    ///
    /// # Errors
    /// `node` is not a flow, or a receiver machine's events failed to elaborate.
    pub fn carries(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let line = self.line_of(node).ok_or(QueryErr::Invalid)?;
        let mut out: BTreeSet<Holder> = line.items().map(|it| Holder::Decl(it.sym())).collect();
        if line.carries_more() {
            out.extend(line.ops().map(|op| Holder::Decl(op.sym())));
            let to = line.to();
            for machine in to.machines() {
                self.flows().events(machine.id())?;
            }
            let to_id = to.id();
            for sym in self.signed().names().symbols().design_ids() {
                if let Some(v) = VariantId::of(sym)
                    && self.flows().takes(to_id, FlowItem::Event(v)).taken()
                {
                    out.insert(Holder::Decl(sym));
                }
            }
        }
        Ok(out)
    }

    /// Every event variant and record sent via `send` by `node`.
    ///
    /// # Errors
    /// `node` is not a step or callable kind, or its body/send failed.
    pub fn sends_of(&self, node: Holder) -> Result<BTreeSet<Holder>, QueryErr> {
        let mut out = BTreeSet::new();
        let sym = match node {
            Holder::Line(line) => {
                let step = self.step_of_line(line)?;
                step.step.guard.as_ref()?;
                if let Some(step_line) = &step.step.line {
                    let case = step.step.by.as_case();
                    self.add_sends(
                        BodyKey::Transition(step_line.step),
                        |sent| sent.entry.is_none_or(|e| case == Some(e.case)),
                        &mut out,
                    )?;
                }
                return Ok(out);
            }
            Holder::Decl(sym) => sym,
        };
        if let Some(rule) = RuleId::of(sym) {
            if let Some(viewed) = self.bodies().view(rule) {
                viewed.opened()?;
                self.add_sends(BodyKey::Rule(rule), |_| true, &mut out)?;
            } else {
                self.check_not_broken(sym)?;
            }
            return Ok(out);
        }
        if let Some(effect) = EffectId::of(sym) {
            let doer = Doer::Effect(effect);
            self.bodies().open(doer)?;
            self.add_sends(BodyKey::Effect(effect), |_| true, &mut out)?;
            for rule in self.stated_of(Callee::from(doer)) {
                self.add_sends(BodyKey::Rule(rule), |_| true, &mut out)?;
            }
            return Ok(out);
        }
        if let Some((doer, callable)) = MethodId::of(sym)
            .map(|m| (Doer::Method(m), Callable::Method(m)))
            .or_else(|| AnswerId::of(sym).map(|a| (Doer::Answer(a), Callable::Answer(a))))
        {
            self.bodies().open(callable)?;
            self.bodies().open(doer)?;
            self.check_not_broken(sym)?;
            self.add_sends(BodyKey::from(callable), |_| true, &mut out)?;
            self.add_sends(BodyKey::from(doer), |_| true, &mut out)?;
            for rule in self.stated_of(Callee::from(doer)) {
                self.add_sends(BodyKey::Rule(rule), |_| true, &mut out)?;
            }
            return Ok(out);
        }
        let op = OpId::of(sym).ok_or(QueryErr::Invalid)?;
        if !self.signed().sigs().of(op)?.made() {
            return Ok(out);
        }
        for (rule, _) in self.promised(ReadBy::Op(op)) {
            self.add_sends(BodyKey::Rule(rule), |_| true, &mut out)?;
        }
        Ok(out)
    }

    fn add_sends(
        &self,
        body: BodyKey,
        pred: impl Fn(&super::flow::Sent) -> bool,
        out: &mut BTreeSet<Holder>,
    ) -> Result<(), QueryErr> {
        for (_, sent) in self.flows().written(body) {
            if !sent.made || sent.makes.call().is_some() || !pred(sent) {
                continue;
            }
            if let Some(why) = &sent.unread {
                return Err(why.into());
            }
            for item in sent.makes.items() {
                match *item {
                    FlowItem::Event(v) => {
                        out.insert(Holder::Decl(v.symbol()));
                    }
                    FlowItem::Data(r) => {
                        out.insert(Holder::Decl(r.symbol()));
                    }
                    FlowItem::Op(_) => {}
                }
            }
        }
        Ok(())
    }

    /// Formats a node value as the design names it.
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
                    LineAt::Flow(at) => files
                        .node(at)
                        .and_then(fair_syntax::Node::<fair_syntax::FlowDecl>::line_text),
                };
                text.map_or_else(
                    || holder.as_value(symbols),
                    |t| CitedText::new().text("`").text(&t).text("`"),
                )
            }
        }
    }

    /// Picks the innermost bound design node for a model-rule break or undecided finding.
    #[must_use]
    pub fn place_model_bindings(&self, bindings: &[(Name, ModelValue<'_>)]) -> Option<NodeRef> {
        let mut best: Option<(Holder, NodeRef)> = None;
        for (_, value) in bindings {
            if let EvalValue::Node(holder) = *value.raw()
                && let Some(node) = self.holder_design_node(holder)
                && best.is_none_or(|(cur, _)| self.is_under(holder, cur, false))
            {
                best = Some((holder, node));
            }
        }
        best.map(|(_, node)| node)
    }

    fn holder_design_node(&self, holder: Holder) -> Option<NodeRef> {
        let names = self.signed().names();
        let symbols = names.symbols();
        let at = match holder {
            Holder::Line(line) => line.node(),
            Holder::Decl(sym) if symbols.is_design(sym) => symbols
                .node(sym)
                .or_else(|| FieldId::of(sym).map(|f| NodeRef::from(symbols.at(f).name)))
                .or_else(|| VariantId::of(sym).map(|v| NodeRef::from(symbols.at(v))))
                .or_else(|| {
                    let folder = names.folder_of(ModuleId::of(sym)?)?;
                    names
                        .files()
                        .parsed()
                        .sources()
                        .find(|(_, src)| src.folder() == &folder)
                        .and_then(|(_, src)| src.file().first_node())
                })?,
            Holder::Decl(_) => return None,
        };
        (!at.file.is_std()).then_some(at)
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
        let Some(model) = self.machine(machine) else {
            return Err(QueryErr::Model(machine.symbol()));
        };
        let target = NodeRef::from(trans);
        if let Some(step) = model?.steps().find(|s| {
            s.step.line.as_ref().is_some_and(|c| c.step.0 == target)
                && s.step.by.as_case() == Some(nth)
        }) {
            return Ok(step);
        }
        self.bodies().open(StepLine(target))?;
        Err(QueryErr::Model(machine.symbol()))
    }

    fn check_not_broken(&self, sym: Sym) -> Result<(), QueryErr> {
        self.signed()
            .names()
            .symbols()
            .broken(sym)
            .map_or(Ok(()), |w| Err(w.into()))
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
    fn tys(&mut self, model: &Modelled, tys: &[TyId]) -> Result<(), QueryErr> {
        for &ty in tys {
            self.ty(model, ty)?;
        }
        Ok(())
    }

    fn ty(&mut self, model: &Modelled, ty: TyId) -> Result<(), QueryErr> {
        if !self.seen.insert(ty) {
            return Ok(());
        }
        let types = model.signed().types();
        match types.kind(types.unrefined(ty)) {
            TyForm::Error(why) => return Err((&why.0).into()),
            TyForm::Record(f) => {
                self.tys(model, &f.args)?;
                self.record(model, f.of)?;
            }
            TyForm::Enum(f) => {
                self.tys(model, &f.args)?;
                self.enumeration(model, f.of)?;
            }
            TyForm::Arm(arm) => self.variant(model, arm.0)?,
            TyForm::Listed(f) => self.ty(model, f.of)?,
            TyForm::Optional(f) => self.ty(model, f.0)?,
            TyForm::Refined(f) => self.ty(model, f.of)?,
            TyForm::Map(f) => self.tys(model, &[f.key, f.value])?,
            TyForm::Tuple(f) => self.tys(model, &f.0)?,
            TyForm::Sum(f) => self.tys(model, &f.0)?,
            TyForm::Met(f) => {
                for &(of, _) in &f.0 {
                    self.interface(model, of)?;
                }
            }
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::None(_)
            | TyForm::Param(_)
            | TyForm::Ref(_)
            | TyForm::Var(_) => {}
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
        let Some(laid) = LaidOut::found(model.signed().names().layouts(), of) else {
            return Err(QueryErr::Model(of.symbol()));
        };
        for m in laid.as_ref()?.members() {
            self.found.insert(Holder::Decl(m.member.symbol()));
            self.ty(model, *model.signed().sigs().of(m.member)?)?;
        }
        Ok(())
    }

    fn enumeration(&mut self, model: &Modelled, of: EnumId) -> Result<(), QueryErr> {
        if self.seen_enums.insert(of) {
            for &variant in model.signed().names().symbols().variants(of) {
                self.variant(model, variant)?;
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
