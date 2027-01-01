//! What the design gives beside its terms, read as known values: the
//! attributes in effect, std's functions over the design's own nodes, the
//! members of a node a value names, and the values declared of a record.

use std::collections::BTreeSet;
use std::rc::Rc;

use fair_syntax::NodeRef;

use fair_names::layout::LaidOut;
use fair_names::symbols::{
    ComponentId, ConstId, FieldId, FnId, Group as _, Holder, InterfaceId, MachineId, OfHolder,
    OpId, RecordId, Sym, ValueId,
};
use fair_sema::form::{AttrSite, Valued};
use fair_sema::model::query::QueryErr;
use fair_sema::model::value::{ModelPartial, ModelValue};
use fair_sema::model::view::ViewLayout;
use fair_sema::std_items::WireRoles;
use fair_sema::std_items::role::{CoreNative, ModelFn};
use fair_terms::{Form, Operation, TermRef};
use fair_types::fit::Coercion;
use fair_types::kind::{TyForm, TyId};
use fair_types::role::NodeRole;
use fair_value::{Interim, MemberPath, NoValue, Value};

use super::forms::known_of;
use super::handles::Why;
use super::session::{DeclaredOf, Meaning, Meant, Session};
use super::theory::World;

/// The set of the nodes `each`.
fn nodes(each: impl IntoIterator<Item = Sym>) -> Value {
    let node = |sym| Value::Node(Holder::Decl(sym));
    Value::Set(each.into_iter().map(node).collect())
}

/// The set of the node holders `each`.
fn holders(each: impl IntoIterator<Item = Holder>) -> Value {
    Value::Set(each.into_iter().map(Value::Node).collect())
}

/// Converts a set of walks into its `.fair` `set[list[NAME]]` value.
fn walks_value(walks: BTreeSet<Vec<Sym>>) -> Value {
    Value::Set(
        walks
            .into_iter()
            .map(|walk| {
                Value::List(
                    walk.into_iter()
                        .map(|sym| Value::Node(Holder::Decl(sym)))
                        .collect(),
                )
            })
            .collect(),
    )
}

/// Maps a model query error to the interpreter's [`Why`].
fn query_err(err: QueryErr, of: FnId) -> Why {
    match err {
        QueryErr::Error(why) => Why::Error(why),
        QueryErr::Model(sym) => Why::from(NoValue::Model(sym)),
        QueryErr::At(at) => Why::from(NoValue::Undecided(at)),
        QueryErr::Invalid => Why::from(NoValue::Model(of.symbol())),
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The attribute of the type `record` that the attributes `chain`
    /// make, the nearest first: each field from the nearest that gives it,
    /// or else its default.
    pub(super) fn attribute(
        &mut self,
        chain: &[AttrSite],
        record: RecordId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.attribute_as(chain, record, None, w)
    }

    fn attribute_as(
        &mut self,
        chain: &[AttrSite],
        record: RecordId,
        named: Option<TyId>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let model = self.model;
        let at = chain
            .first()
            .map(|site| site.at)
            .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
        let layout = match LaidOut::found(model.signed().names().layouts(), record) {
            Some(Ok(layout)) => layout,
            Some(Err(why)) => return Err(Why::Error(why.clone())),
            None => return Err(NoValue::Model(record.symbol()).into()),
        };
        let ty = model.signed().types().record_ty(record);
        let bodies = model.bodies();
        let mut given = Vec::with_capacity(layout.members().len());
        for field in layout.members().iter().map(|member| member.member) {
            let written = chain
                .iter()
                .find_map(|site| bodies.sound(*site)?.given(field));
            let root = match written {
                Some(term) => term,
                None => match bodies.open(Valued::Default(field)) {
                    Ok(Some(default)) => default.root(),
                    Ok(None) | Err(_) => return Err(NoValue::Model(field.symbol()).into()),
                },
            };
            let value = if w.tracks_value_cost() {
                let goal = self
                    .head()
                    .over(super::session::Opens::Goal, self.moments());
                self.framed(goal, Vec::new(), |session| session.meant(root, w))
            } else {
                self.callee(Vec::new(), |session| session.meant(root, w))
            };
            given.push((field, root.ty(), value));
        }
        if let Some(ty) = ty {
            let given = given
                .into_iter()
                .map(|(field, _, value)| Ok((field, value?)))
                .collect::<Result<Vec<_>, Why>>()?;
            return self.record_made(ty, given, w);
        }
        if w.tracks_value_cost() {
            let parts: Vec<Meant<'m, W>> = given
                .into_iter()
                .map(|(_, _, value)| value)
                .collect::<Result<Vec<_>, Why>>()?;
            let made_ty = named
                .or_else(|| parts.first().map(|p| p.ty))
                .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
            let sort = self.sort_of(made_ty, w)?;
            let mut read = Vec::with_capacity(parts.len());
            for meant in parts {
                let value = self.value(meant.clone(), w)?;
                read.push(super::session::ReadAt { value, meant });
            }
            let values = read.iter().map(|part| part.value.clone()).collect();
            let arm = super::handles::ArmOf::Record(record);
            let at = super::handles::ArmAt::new(0, arm, model);
            let made = Meant::answer(w.make(&sort, at, values), made_ty, w)?;
            return Ok(made.made_of(arm, read));
        }
        // A record no term of the design has the type of is a known value,
        // held at the type of its first field, as it has no other.
        let first = given
            .first()
            .map(|(_, field_ty, value)| value.as_ref().map_or(*field_ty, |v| v.ty));
        let Some(ty) = first else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        // A field with no known value keeps its reason.
        let fields: Vec<_> = given
            .into_iter()
            .map(|(field, _, value)| {
                let part = match value {
                    Ok(value) => match value.known_part() {
                        Some(part) => Ok(part.clone()),
                        None => Err(NoValue::Undecided(at)),
                    },
                    Err(why) => Err(why.no_value()),
                };
                (field, part)
            })
            .collect();
        let made = Interim::record(record, model.signed().names().layouts(), fields)?;
        Ok(Meant::known(made, ty))
    }

    /// The attribute of the type `record` that `node` carries in effect,
    /// each field from the nearest attribute that gives it or else its
    /// default, and none where it carries none, which is read as `absent`.
    fn attr_of(
        &mut self,
        node: Holder,
        record: RecordId,
        absent: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.attr_of_as(node, record, None, absent, w)
    }

    fn attr_of_as(
        &mut self,
        node: Holder,
        record: RecordId,
        named: Option<TyId>,
        absent: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let chain = self.model.attr_chain(node, record);
        if chain.is_empty() {
            return Ok(known_of(Value::None, absent));
        }
        let made = self.attribute_as(&chain, record, named, w)?;
        if w.tracks_value_cost() {
            return self.optional_made(Some(made), absent, w);
        }
        Ok(made.retyped(absent))
    }

    /// The wire's spelling of the member `named` is, a value of an enum
    /// spelled as its variant is; none where it is no member.
    fn name_of_value(
        &mut self,
        named: &Value,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Option<Result<Value, Why>> {
        Some(self.name_of(named.named()?, (ty, at), w))
    }

    /// The text of the member `member` as the wire spells it: its
    /// `wire_name`, else as the `wire` case its holder carries spells it,
    /// by the native `spell_wire` called at `at`, else as the design writes
    /// it.
    fn name_of(&mut self, member: Sym, (ty, at): (TyId, NodeRef), w: &mut W) -> Result<Value, Why> {
        let WireRoles {
            wire,
            case,
            name: wire_name,
            text,
        } = self.model.vocab().wire();
        let symbols = self.model.signed().names().symbols();
        let written = symbols.get(member).name().as_str().to_owned();
        let named = self.attr_of(Holder::Decl(member), wire_name, ty, w)?;
        let name = named
            .known_part()
            .and_then(|named| named.whole_field(|field| field == text));
        if let Some(name) = name {
            let Value::Text(name) = name else {
                return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
            };
            return Ok(Value::Text(name.clone()));
        }
        let Some(holder) = member.above(symbols) else {
            return Ok(Value::text(written));
        };
        let spelled = self.attr_of(Holder::Decl(holder), wire, ty, w)?;
        let case = (spelled.known_part())
            .and_then(|spelled| spelled.whole_field(|field| field == case))
            .cloned();
        let Some(case) = case else {
            return Ok(Value::text(written));
        };
        let args = [case, Value::text(written)];
        let spelling = self.core_native_call(CoreNative::SpellWire, &args, at, w)?;
        // The spelling is std's `spell_wire`, which gives a text.
        let fair_value::EvalValue::Text(spelling) = spelling else {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        };
        Ok(Value::text(spelling.to_string()))
    }

    /// The text of the shown `member` of `element` in a view's line: the
    /// value its path reads of the element, `none` where the path passes
    /// through `none`, or a function's at the element, spelled as the
    /// view's layout spells it; none where it has none.
    fn view_cell(
        &mut self,
        member: &MemberPath,
        element: &fair_value::EvalValue,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<Option<String>, Why> {
        let value = if let [step] = member.steps()
            && let Some(function) = FnId::of(*step)
        {
            let called = self.call_known(
                fair_names::symbols::Callable::Fn(function),
                &[Interim::from(element.clone())],
                at,
                w,
            )?;
            let Some(value) = called.known_part().and_then(Interim::whole) else {
                return Ok(None);
            };
            value.clone().leave()?
        } else {
            let mut value = element;
            for step in member.steps() {
                // A path through `none` reaches no value, as `none` writes none.
                if let fair_value::EvalValue::None = value {
                    break;
                }
                let Some(next) = FieldId::of(*step).and_then(|field| value.field(field)) else {
                    return Ok(None);
                };
                value = next;
            }
            value.clone()
        };
        ViewLayout::spelled(self.model, &value, |variant, mark, name| {
            let word = self.attr_of(Holder::Decl(variant.symbol()), mark, ty, w)?;
            let word = (word.known_part())
                .and_then(|word| word.whole_field(|field| field == name))
                .cloned()
                .map(Value::leave)
                .transpose()?;
            Ok(word
                .as_ref()
                .and_then(fair_value::EvalValue::optional_text)
                .flatten()
                .map(str::to_owned))
        })
    }

    /// `name_of(v)` for a symbolic value of an enum type (including one
    /// coerced to `NAME` via `Coercion::Variant`): chooses each variant's wire
    /// spelling by `is_variant`.
    pub(super) fn name_of_symbolic(
        &mut self,
        arg_term: TermRef<'m>,
        subject: &Meant<'m, W>,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let enum_subject =
            if let Form::Op(Operation::Coerce(Coercion::Variant(_), inner)) = arg_term.form() {
                self.meant(inner, w)?
            } else {
                subject.clone()
            };
        let Ok(variants) = self.variants_of(enum_subject.ty) else {
            return Ok(None);
        };
        if variants.is_empty() {
            return Ok(None);
        }
        let text_sort = self.sort_of(ty, w)?;
        let mut cases = Vec::with_capacity(variants.len());
        for variant in variants {
            let cond = self.is_variant(enum_subject.clone(), variant, enum_subject.ty, w)?;
            let when = cond.into_truth(w)?;
            let Ok(fair_value::EvalValue::Text(spelled)) =
                self.name_of(variant.symbol(), (ty, at), w)?.leave()
            else {
                return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
            };
            let text = w.text(&spelled, &text_sort);
            cases.push((when, text));
        }
        let chosen = w.choose(&text_sort, cases, true);
        Ok(Some(Meant::answer(chosen, ty, w)?))
    }

    /// The value, of `ty`, of std's model function `of`, read as `model` says,
    /// at the known `args`: one match over `ModelFn`.
    pub(super) fn model_call(
        &mut self,
        (of, model): (FnId, ModelFn),
        args: &[Interim],
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let layer = self.model;
        let ty = self.resolved(ty);
        let unread = || Why::from(NoValue::Model(of.symbol()));
        let wholes: Vec<Option<Value>> = (args.iter())
            .map(|arg| arg.clone().into_whole().ok())
            .collect();
        let arg = |nth: usize| wholes.get(nth).and_then(Option::as_ref);
        let node_arg = || match arg(0) {
            Some(Value::Node(n)) => Ok(*n),
            _ => Err(unread()),
        };
        let query_set = |res: Result<BTreeSet<Holder>, QueryErr>| {
            res.map(holders).map_err(|e| query_err(e, of))
        };
        let symbols = layer.signed().names().symbols();
        let value = match model {
            ModelFn::Ops => nodes(symbols.design_ids().filter(|sym| OpId::of(*sym).is_some())),
            ModelFn::OpsOf => self.laid_out_members(arg(0), true, of)?,
            ModelFn::Fields => self.laid_out_members(arg(0), false, of)?,
            ModelFn::States => {
                let machine = Sym::of_holder(node_arg()?)
                    .and_then(MachineId::of)
                    .ok_or_else(unread)?;
                let line = match layer.signed().sigs().of(machine) {
                    Ok(sig) => sig.line.as_ref().map_err(|why| Why::Error(why.clone()))?,
                    Err(why) => return Err(Why::Error(why.clone())),
                };
                let variants = symbols.variants(line.states);
                nodes(variants.iter().map(|variant| variant.symbol()))
            }
            ModelFn::Types => {
                let Some(Value::Type(named)) = arg(0) else {
                    return Err(unread());
                };
                let arms = layer.signed().types().ty(*named).arms_of().into_iter();
                let arms: BTreeSet<Value> = arms.map(|arm| Value::Type(arm.id())).collect();
                Value::Set(arms)
            }
            ModelFn::Flows => holders(layer.lines().map(|line| line.holder())),
            ModelFn::RefinedBy => self.refined_by(node_arg()?, w),
            ModelFn::Declared => {
                let Some(Value::Type(named)) = arg(0) else {
                    return Err(unread());
                };
                let named = self.resolved(*named);
                if !layer.signed().tells_declared(named) {
                    return Err(unread());
                }
                self.declared_set(named, w)?
            }
            ModelFn::AttrOf => {
                let (Some(Value::Node(node)), Some(Value::Type(named))) = (arg(0), arg(1)) else {
                    return Err(unread());
                };
                let named = self.resolved(*named);
                let record = (layer.signed().types().ty(named).laid_out_by()).ok_or_else(unread)?;
                return self.attr_of_as(*node, record, Some(named), ty, w);
            }
            ModelFn::NameOf => self
                .name_of_value(arg(0).ok_or_else(unread)?, (ty, at), w)
                .ok_or_else(unread)??,
            ModelFn::ViewLines => {
                let (Some(view), Some(elements)) = (arg(0), arg(1)) else {
                    return Err(unread());
                };
                let lines = self.view_lines(view, elements, (ty, at), w)?;
                Value::List(lines.ok_or_else(unread)?)
            }
            ModelFn::Inside => {
                let Some(Value::Type(kind)) = arg(1) else {
                    return Err(unread());
                };
                query_set(layer.inside(node_arg()?, self.resolved(*kind)))?
            }
            ModelFn::OwnerOf => layer.owner_of(node_arg()?).map_or(Value::None, Value::Node),
            ModelFn::ImportsOf => query_set(layer.imports_of(node_arg()?))?,
            ModelFn::StepsOf => query_set(layer.steps_of(node_arg()?))?,
            ModelFn::CallsOf => {
                let calls = layer.calls_of(node_arg()?).map_err(|e| query_err(e, of))?;
                Value::List(calls.into_iter().map(Value::Node).collect())
            }
            ModelFn::ReadsOf => query_set(layer.reach_of(node_arg()?, false))?,
            ModelFn::WritesOf => query_set(layer.reach_of(node_arg()?, true))?,
            ModelFn::EndsMachine => Value::Truth(
                layer
                    .ends_machine(node_arg()?)
                    .map_err(|e| query_err(e, of))?,
            ),
            ModelFn::ServedBy => query_set(layer.served_by(node_arg()?))?,
            ModelFn::OpenIn => query_set(layer.open_in(node_arg()?))?,
            ModelFn::CarriedTo => query_set(layer.carried(node_arg()?, false))?,
            ModelFn::CarriedBack => query_set(layer.carried(node_arg()?, true))?,
            ModelFn::HeldIn => query_set(layer.held_in(node_arg()?))?,
            ModelFn::Carries => query_set(layer.carries(node_arg()?))?,
            ModelFn::TakesOf => query_set(layer.takes_of(node_arg()?))?,
            ModelFn::SendsOf => query_set(layer.sends_of(node_arg()?))?,
            ModelFn::WalksOf => walks_value(crate::cost::walks_of(self.within, node_arg()?, of)?),
            ModelFn::ElementsOf => query_set(layer.elements_of(node_arg()?))?,
        };
        Ok(known_of(value, ty))
    }

    /// The lines the layout of `view` writes of the list `elements`; none
    /// where it states no layout or a cell has no text.
    fn view_lines(
        &mut self,
        view: &Value,
        elements: &Value,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<Option<Box<[Value]>>, Why> {
        let view = ModelPartial::whole(ModelValue::new(self.model, view.clone().leave()?));
        let Ok(Some(laid)) = ViewLayout::read(&view) else {
            return Ok(None);
        };
        let elements = elements.clone().leave()?;
        let Some(elements) = elements.members() else {
            return Ok(None);
        };
        let lines = laid.lines(elements, |member, element| {
            self.view_cell(member, element, (ty, at), w)
        })?;
        Ok(lines.map(|lines| lines.into_iter().map(Value::text).collect()))
    }

    /// Members of an interface (`is_interface`) or record (`!is_interface`).
    fn laid_out_members(
        &self,
        arg: Option<&Value>,
        is_interface: bool,
        of: FnId,
    ) -> Result<Value, Why> {
        let unread = || Why::from(NoValue::Model(of.symbol()));
        let Some(Value::Node(holder)) = arg else {
            return Err(unread());
        };
        let layouts = self.model.signed().names().layouts();
        let found = if is_interface {
            let interface = Sym::of_holder(*holder)
                .and_then(InterfaceId::of)
                .ok_or_else(unread)?;
            LaidOut::found(layouts, interface).map(|res| {
                res.as_ref()
                    .map(|ops| nodes(ops.members().iter().map(|op| op.member.symbol())))
            })
        } else {
            let record = Sym::of_holder(*holder)
                .and_then(RecordId::of)
                .ok_or_else(unread)?;
            LaidOut::found(layouts, record).map(|res| {
                res.as_ref()
                    .map(|fields| nodes(fields.members().iter().map(|field| field.member.symbol())))
            })
        };
        match found {
            Some(Ok(set)) => Ok(set),
            Some(Err(why)) => Err(Why::Error(why.clone())),
            None => Ok(nodes([])),
        }
    }

    /// Components of the design carrying `std.world.part_of { of = target }`.
    fn refined_by(&mut self, target: Holder, w: &mut W) -> Value {
        let Some((refines_record, of_field)) = self.model.vocab().component_refines() else {
            return Value::Set(BTreeSet::new());
        };
        let candidates: Vec<Sym> = self
            .model
            .signed()
            .names()
            .symbols()
            .design_ids()
            .filter(|sym| ComponentId::of(*sym).is_some())
            .collect();
        let mut matched = BTreeSet::new();
        for candidate in candidates {
            let holder = Holder::Decl(candidate);
            let chain = self.model.attr_chain(holder, refines_record);
            if chain.is_empty() {
                continue;
            }
            let Ok(meant) = self.attribute(&chain, refines_record, w) else {
                continue;
            };
            let target_val = meant
                .known_part()
                .and_then(|part| part.whole_field(|f| f == of_field));
            if target_val == Some(&Value::Node(target)) {
                matched.insert(Value::Node(holder));
            }
        }
        Value::Set(matched)
    }

    /// The member `field` of the node `node` names: an op's
    /// input and result types, a field's type, a flow's items and ends.
    pub(super) fn node_member(&mut self, node: Holder, field: FieldId) -> Meaning<'m, W> {
        let layer = self.model;
        let role = layer.signed().roles().node_role(field);
        let unread = || Why::from(NoValue::Model(field.symbol()));
        let ty = *layer
            .signed()
            .sigs()
            .of(field)
            .map_err(|why| Why::Error(why.clone()))?;
        let carried = |carried: Option<&fair_types::OpValue>| {
            carried.map_or(Value::None, |carried| Value::Type(carried.ty))
        };
        let flow_line = || layer.line_of(node).ok_or_else(unread);
        let op_sig = || -> Result<_, Why> {
            let node = Sym::of_holder(node).ok_or_else(unread)?;
            let op = OpId::of(node).ok_or_else(unread)?;
            layer
                .signed()
                .sigs()
                .of(op)
                .map_err(|why| Why::Error(why.clone()))
        };
        let value = match role {
            Some(NodeRole::FlowItems) => {
                let line = flow_line()?;
                Value::Set(
                    line.items()
                        .map(|item| Value::Node(Holder::Decl(item.sym())))
                        .collect(),
                )
            }
            Some(NodeRole::FlowFrom) => Value::Node(Holder::Decl(flow_line()?.from().sym())),
            Some(NodeRole::FlowTo) => Value::Node(Holder::Decl(flow_line()?.to().sym())),
            Some(NodeRole::OpInput) => {
                let sig = op_sig()?;
                carried(sig.one_input().map(|one| &one.value))
            }
            Some(NodeRole::OpInputs) => {
                let sig = op_sig()?;
                Value::List(
                    sig.inputs
                        .iter()
                        .map(|one| Value::Type(one.value.ty))
                        .collect(),
                )
            }
            Some(NodeRole::OpResult) => carried(op_sig()?.result.as_ref()),
            Some(NodeRole::FieldType) => {
                let node = Sym::of_holder(node).ok_or_else(unread)?;
                let member = FieldId::of(node).ok_or_else(unread)?;
                let held = layer
                    .signed()
                    .sigs()
                    .of(member)
                    .map_err(|why| Why::Error(why.clone()))?;
                Value::Type(*held)
            }
            None => return Err(unread()),
        };
        Ok(known_of(value, ty))
    }

    /// Each value declared of the record `record`, by a value line or a
    /// const, in the order declared, with its value or why it has none,
    /// asked once per record.
    pub(super) fn declared_of(&mut self, record: RecordId, w: &mut W) -> Rc<[DeclaredOf]> {
        if let Some(found) = self.memo.records.get(&record) {
            return Rc::clone(found);
        }
        let signed = self.model.signed();
        let is_of = |of: &Sym| {
            let ty = signed.declared_ty(*of);
            ty.is_some_and(|ty| signed.types().ty(ty).laid_out_by() == Some(record))
        };
        let each = signed.names().symbols().ids().filter(is_of);
        let found: Rc<[DeclaredOf]> = each.map(|of| (of, self.declared_by(of, w))).collect();
        self.memo.records.insert(record, Rc::clone(&found));
        found
    }

    /// The set of the values that the design declares of the record type
    /// `asked`, less those a refinement of it does not take.
    fn declared_set(&mut self, asked: TyId, w: &mut W) -> Result<Value, Why> {
        let signed = self.model.signed();
        let mut values = BTreeSet::new();
        for of in signed.declared_of(asked) {
            match self.declared_by(of, w) {
                // A value whose own line holds an error is shown as that error.
                Err(Why::Error(_)) => {}
                value => {
                    values.insert(value?.into_whole()?);
                }
            }
        }
        let (mut refines, mut own) = (Vec::new(), asked);
        while let TyForm::Refined(refined) = signed.types().kind(own) {
            refines.push(refined.by);
            own = refined.of;
        }
        let values = self.refined_values(values, (asked, own), &refines, w)?;
        Ok(Value::Set(values))
    }

    /// The value that `of`, a value line or a const of a record type, declares.
    fn declared_by(&mut self, of: Sym, w: &mut W) -> Result<Interim, Why> {
        let signed = self.model.signed();
        let unread = || Why::from(NoValue::Model(of));
        let at = signed.names().symbols().node(of).ok_or_else(unread)?;
        let meant = self.declared_at(of, at, w)?;
        let known = meant.known_part().cloned();
        let known = known.ok_or(Why::from(NoValue::Undecided(at)))?;
        let record = (signed.types().ty(meant.ty).laid_out_by()).ok_or_else(unread)?;
        Ok(known.upcast(record, signed.names().layouts())?)
    }

    /// The value that `of`, a value line or a const, declares, of the type it
    /// declares it at, read at `at`.
    pub(super) fn declared_at(&mut self, of: Sym, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        let unread = || Why::from(NoValue::Model(of));
        let ty = self.model.signed().declared_ty(of).ok_or_else(unread)?;
        let meant = match (ValueId::of(of), ConstId::of(of)) {
            (Some(value), _) => self.declared_value(value, ty, at, w)?,
            (_, Some(constant)) => self.constant_value(constant, ty, at, w)?,
            (None, None) => return Err(unread()),
        };
        Ok(meant.retyped(ty))
    }
}
