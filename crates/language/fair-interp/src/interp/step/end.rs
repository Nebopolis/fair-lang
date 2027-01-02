//! What a session across an end step of a lifespan answers: a clean end between
//! steps, or a cut after a call of a step in the lifespan.

use fair_lang_base::Rational;
use fair_names::symbols::{FieldId, Group as _, Holder, MachineId, RuleId};
use fair_sema::model::handles::{MachineRef, State};
use fair_sema::model::lifespan::{CutStep, EndStep, KeptCollection, KeptCollectionKind};
use fair_sema::model::place::Place;
use fair_syntax::NodeRef;
use fair_types::kind::TyId;
use fair_value::{Interim, NoValue, Value};

use super::super::atom::Atom;
use super::super::gave::OfCall;
use super::super::handles::{Given, GivenOf, Why};
use super::super::machine::opened_rule;
use super::super::outcome::{Outcome, Typing};
use super::super::plan::{Made, StepPlan};
use super::super::precondition::CallIndex;
use super::super::session::{
    Across, EndMay, Instance, Interpreting, Meant, Opening, Opens, Session, Truthful,
};
use super::super::theory::World;
use super::super::truths::{self, is_known};
use super::{CallAsked, CallStop, Called, Parts, Taking};
use crate::moment::Moment;

fn is_stated_member_field(end: EndStep<'_>, col: &KeptCollection, field: FieldId) -> bool {
    end.machines().any(|m| {
        m.collection() == Some(&col.place)
            && end.stated().touches(|p| {
                p.root() == m.doer().root()
                    && p.path().first().and_then(|part| part.field()) == Some(field)
            })
    })
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives what `end`, an end step of a lifespan, says: for a cut, the cut step
    /// stopped after its prefix of calls followed by the lifespan ending; for a
    /// clean end, the lifespan ending directly from `Moment::Before`.
    pub(super) fn take_end(
        &mut self,
        plan: &StepPlan<'m>,
        end: EndStep<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        self.take_end_between(
            plan,
            &plan.calls,
            plan.served_rule,
            end,
            (Moment::Before, Moment::After),
            cursor,
            w,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "parameterizes take_end across arbitrary stage moments"
    )]
    pub(super) fn take_end_between(
        &mut self,
        plan: &StepPlan<'m>,
        stage_calls: &[Made<'m>],
        served_rule: Option<RuleId>,
        end: EndStep<'m>,
        (start, end_at): (Moment, Moment),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        if let Some((cut, _)) = end.cut() {
            return match cut {
                CutStep::Machine(step) => self.take_step_between(
                    plan,
                    stage_calls,
                    served_rule,
                    step,
                    Some(end),
                    (start, end_at),
                    None,
                    false,
                    cursor,
                    w,
                ),
                CutStep::Lone(lone) => {
                    let (taking, asked) = self.take_lone_between(
                        plan,
                        stage_calls,
                        served_rule,
                        lone,
                        Some(end),
                        (start, end_at),
                        cursor,
                        w,
                    );
                    (vec![taking], asked)
                }
            };
        }
        let mut parts: Parts<'m, W> = Vec::new();
        let mut calls = Vec::new();
        let goal = Opening {
            gave_of: OfCall::first(),
            ..(self.head()).over(Opens::Goal, (start, Some(end_at)))
        };
        self.framed(goal, Vec::new(), |session| {
            session.finish_end_between(end, (start, end_at), (&mut parts, &mut calls), cursor, w);
        });
        for (of, part) in parts {
            let given = Given::new(of, None, self.model);
            self.assume(part, given, w);
        }
        let asked = match cursor {
            CallStop::All => Ok(Vec::new()),
            CallStop::At { extracted, .. } => std::mem::replace(extracted, Ok(Vec::new())),
        };
        let taking = Taking {
            event: Some(end.event()),
            holds: w.truth_of(true),
            calls,
        };
        (vec![taking], asked)
    }

    /// Finishes an end step of a lifespan from `before_end` to `end_at`:
    /// start-outcome rules (`:=` / `:∈`) set their targets, and every machine
    /// in the lifespan whose state starts anew lands in an initial state where
    /// no start rule states its state or collection.
    pub(super) fn finish_end_between(
        &mut self,
        end: EndStep<'m>,
        (before_end, end_at): (Moment, Moment),
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        let moments = (before_end, end_at);
        match cursor {
            CallStop::All => {
                let named = self.named_len();
                let mut assumed_rules: Vec<RuleId> = end.says().to_vec();
                if let EndMay::Only(nth) = self.end_may
                    && let Some(&rule) = end.allows().get(nth)
                {
                    assumed_rules.push(rule);
                }
                for rule in assumed_rules {
                    let given = GivenOf::Rule(rule, None);
                    let holds = opened_rule(self.model, rule).and_then(|contract| {
                        calls.push(Called {
                            rule,
                            given,
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: Vec::new(),
                            moments,
                            gave_of: OfCall::first(),
                            instance: None,
                        });
                        let frame = self
                            .head()
                            .over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.rule_in(contract, (frame, Vec::new()), w)
                    });
                    if holds.is_err() {
                        let doer = self.end_rule_doer(rule);
                        self.note_unread_rules(end_at, &doer, [rule]);
                    }
                    parts.push((given, holds));
                }
                if matches!(self.end_may, EndMay::Normal) {
                    for &rule in end.allows() {
                        if let Ok(contract) = opened_rule(self.model, rule) {
                            let frame = Opening {
                                instance: self.standing_of(contract),
                                ..self
                                    .head()
                                    .over(Opens::Callee, (moments.0, Some(moments.1)))
                            };
                            let call_rule = self.rule_of_call((rule, contract), frame, Vec::new());
                            self.collect_may_rule(&call_rule, w);
                        } else {
                            let doer = self.end_rule_doer(rule);
                            self.note_unread_rules(end_at, &doer, [rule]);
                        }
                    }
                }
                self.named_calls(named, parts, w);
                for col in end.kept_collections() {
                    let kept = self.end_kept_collection(end, col, moments, w);
                    parts.push((GivenOf::Step, kept));
                }
                let starting: Vec<_> = end.starting_machines().collect();
                for &machine in &starting {
                    self.end_machine_defaults(end, machine, moments, parts, w);
                }
                for machine in end.machines() {
                    if machine.collection().is_some() && !starting.contains(&machine) {
                        self.end_kept_machine_rules(end, machine, moments, parts, w);
                    }
                }
                self.settle_gaves((parts, calls), w);
            }
            CallStop::At {
                target,
                recording,
                extracted,
                later: following,
                ..
            } => {
                self.settle_gaves((parts, calls), w);
                let nth = match target {
                    CallIndex::Before | CallIndex::Direct(_) => {
                        self.register_later_calls(std::mem::take(following), w);
                        return;
                    }
                    CallIndex::Own => None,
                    CallIndex::May(nth) => Some(*nth),
                };
                let was_recording = std::mem::replace(&mut self.recording, *recording);
                *extracted = self.end_asked(end, before_end, nth, w);
                self.recording = was_recording;
            }
        }
    }

    fn end_rule_doer(&self, rule: RuleId) -> Place {
        let machine = opened_rule(self.model, rule)
            .ok()
            .and_then(|c| self.model.rule_machine(c))
            .or_else(|| {
                let symbols = self.model.signed().names().symbols();
                Holder::Decl(rule.symbol())
                    .parent(symbols)
                    .and_then(MachineId::of)
            });
        machine.map_or_else(Place::doer, |m| self.model.machine_instance(m))
    }

    /// For a kept-member collection (`list[R]`, `set[R]`, or `map[K, R]` where `R` has a
    /// kept `via unique` field), relates `col` at `before_end` and `end_at`: the same
    /// members are present after the end with each outliving field unchanged, while
    /// other fields (and list order) are left free for start rules or arbitrary values.
    fn end_kept_collection(
        &mut self,
        end: EndStep<'m>,
        col: &KeptCollection,
        (before_end, end_at): (Moment, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = end.at();
        let before_atom = Atom::held(&col.place, before_end);
        let after_atom = Atom::held(&col.place, end_at);
        let before_meant = self.atom(&before_atom, col.ty, at, w)?;
        let after_meant = self.atom(&after_atom, col.ty, at, w)?;
        let after_is_left = self.is_left(&after_atom);
        match col.kind {
            KeptCollectionKind::List { member } | KeptCollectionKind::Set { member } => self
                .end_kept_list_or_set(
                    end,
                    col,
                    (before_meant, after_meant),
                    self.resolved(member),
                    after_is_left,
                    w,
                ),
            KeptCollectionKind::Map { key, member } => self.end_kept_map(
                end,
                col,
                (before_meant, after_meant),
                (key, self.resolved(member)),
                after_is_left,
                w,
            ),
        }
    }

    fn end_kept_list_or_set(
        &mut self,
        end: EndStep<'m>,
        col: &KeptCollection,
        (before_meant, after_meant): (Meant<'m, W>, Meant<'m, W>),
        member: TyId,
        after_is_left: bool,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = end.at();
        let scope = self.plain_scope(at);
        let sort = self.sort_of(col.ty, w)?;
        let mut all = Vec::new();
        if let (Some(known_before), Some(known_after)) =
            (before_meant.known_members(), after_meant.known_members())
        {
            if known_before.len() != known_after.len() {
                return Ok(w.truth_of(false));
            }
            for (from, to) in [(&known_before, &known_after), (&known_after, &known_before)] {
                for &a_val in from {
                    let a = Meant::known(Interim::from(a_val.clone()), member);
                    let mut found = Vec::with_capacity(to.len());
                    for &b_val in to {
                        let b = Meant::known(Interim::from(b_val.clone()), member);
                        found.push(self.kept_fields_equal(&a, &b, &col.kept_fields, at, w)?);
                    }
                    all.push(truths::any(found, w));
                }
            }
            if after_is_left {
                all.push(self.kept_unique_known(col, &known_after, member, at, w)?);
                for &b_val in &known_after {
                    let b = Meant::known(Interim::from(b_val.clone()), member);
                    all.push(self.unstated_record_field_types(end, col, &b, member, at, w)?);
                }
            }
            return Ok(truths::all(all, w));
        }
        let before = self.value(before_meant, w)?;
        let after = self.value(after_meant, w)?;
        for (from, to) in [(&before, &after), (&after, &before)] {
            let over_from = w.over_collection(from.clone(), &sort);
            let matched = w.every(over_from, 1, &mut |w, a_vals| {
                self.in_member_truth(&scope, &[], w, |s, w| {
                    let a = a_vals
                        .first()
                        .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                    let a = Meant::answer(a.clone(), member, w)?;
                    let over_to = w.over_collection(to.clone(), &sort);
                    Ok(w.some(over_to, 1, &mut |w, b_vals| {
                        s.in_member_truth(&scope, &[], w, |s, w| {
                            let b = b_vals
                                .first()
                                .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                            let b = Meant::answer(b.clone(), member, w)?;
                            s.kept_fields_equal(&a, &b, &col.kept_fields, at, w)
                        })
                    }))
                })
            });
            all.push(matched);
        }
        let int = w.int_sort();
        if let (Some(len_before), Some(len_after)) =
            (w.length(before, &int), w.length(after.clone(), &int))
        {
            all.push(w.equal(len_after, len_before, &int));
        }
        if after_is_left {
            all.push(self.kept_unique_after(col, &after, &sort, member, at, w)?);
            if self.has_unstated_refined_field(end, col, member) {
                let over_after = w.over_collection(after, &sort);
                let typed = w.every(over_after, 1, &mut |w, b_vals| {
                    self.in_member_truth(&scope, &[], w, |s, w| {
                        let b = b_vals
                            .first()
                            .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                        let b = Meant::answer(b.clone(), member, w)?;
                        s.unstated_record_field_types(end, col, &b, member, at, w)
                    })
                });
                all.push(typed);
            }
        }
        Ok(truths::all(all, w))
    }

    fn end_kept_map(
        &mut self,
        end: EndStep<'m>,
        col: &KeptCollection,
        (before_meant, after_meant): (Meant<'m, W>, Meant<'m, W>),
        (key, member): (TyId, TyId),
        after_is_left: bool,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = end.at();
        let scope = self.plain_scope(at);
        let mut all = Vec::new();
        if let (Some(Value::Map(before_pairs)), Some(Value::Map(after_pairs))) =
            (before_meant.whole(), after_meant.whole())
        {
            if before_pairs.len() != after_pairs.len() {
                return Ok(w.truth_of(false));
            }
            for (k, was_val) in before_pairs {
                let Some(is_val) = after_pairs.get(k) else {
                    return Ok(w.truth_of(false));
                };
                let was = Meant::known(Interim::from(was_val.clone()), member);
                let is = Meant::known(Interim::from(is_val.clone()), member);
                all.push(self.kept_fields_equal(&was, &is, &col.kept_fields, at, w)?);
                if after_is_left {
                    all.push(self.unstated_record_field_types(end, col, &is, member, at, w)?);
                }
            }
            return Ok(truths::all(all, w));
        }
        let before = self.value(before_meant, w)?;
        let after = self.value(after_meant, w)?;
        let (before_keys, keys_sort) = self.map_keys(before.clone(), key, w)?;
        let (after_keys, _) = self.map_keys(after.clone(), key, w)?;
        all.push(w.equal(after_keys, before_keys.clone(), &keys_sort));
        let check_fields = after_is_left && self.has_unstated_refined_field(end, col, member);
        let over_keys = w.over_collection(before_keys, &keys_sort);
        let kept = w.every(over_keys, 1, &mut |w, k_vals| {
            self.in_member_truth(&scope, &[], w, |s, w| {
                let k = k_vals
                    .first()
                    .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                let was = s.map_get(before.clone(), k.clone(), member, w)?;
                let is = s.map_get(after.clone(), k.clone(), member, w)?;
                let was = Meant::answer(was, member, w)?;
                let is = Meant::answer(is, member, w)?;
                let eq = s.kept_fields_equal(&was, &is, &col.kept_fields, at, w)?;
                if check_fields {
                    let ft = s.unstated_record_field_types(end, col, &is, member, at, w)?;
                    Ok(truths::both(eq, &ft, w))
                } else {
                    Ok(eq)
                }
            })
        });
        all.push(kept);
        Ok(truths::all(all, w))
    }

    fn kept_fields_equal(
        &mut self,
        a: &Meant<'m, W>,
        b: &Meant<'m, W>,
        kept_fields: &[Box<[FieldId]>],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut eqs = Vec::with_capacity(kept_fields.len());
        for path in kept_fields {
            let mut fa = a.clone();
            let mut fb = b.clone();
            for &field in path {
                let (holder_a, holder_b) = (fa.ty, fb.ty);
                fa = self.carried_field(fa, field, holder_a, w)?;
                fb = self.carried_field(fb, field, holder_b, w)?;
            }
            eqs.push(self.equal(fa, fb, at, w)?);
        }
        Ok(truths::all(eqs, w))
    }

    fn kept_unique_known(
        &mut self,
        col: &KeptCollection,
        members: &[&Value],
        member: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut all = Vec::new();
        for (i, &a_val) in members.iter().enumerate() {
            let a = Meant::known(Interim::from(a_val.clone()), member);
            for &b_val in &members[i + 1..] {
                let b = Meant::known(Interim::from(b_val.clone()), member);
                for &field in &col.kept_unique {
                    let fa = self.carried_field(a.clone(), field, member, w)?;
                    let fb = self.carried_field(b.clone(), field, member, w)?;
                    let eq = self.equal(fa, fb, at, w)?;
                    all.push(w.not(eq));
                }
            }
        }
        Ok(truths::all(all, w))
    }

    fn kept_unique_after(
        &mut self,
        col: &KeptCollection,
        after: &W::Value,
        sort: &W::Sort,
        member: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let scope = self.plain_scope(at);
        match col.kind {
            KeptCollectionKind::List { .. } => {
                let int = w.int_sort();
                let [zero, one] = [0, 1].map(|n| w.number(Rational::from(n), &int));
                let len = w
                    .length(after.clone(), &int)
                    .ok_or_else(|| Why::from(NoValue::Unread(col.ty)))?;
                let last = w.sub(len, one, &int);
                let places = w.over_range((zero, last), None, &int);
                Ok(w.every(places, 2, &mut |w, idxs| {
                    self.in_member_truth(&scope, &[], w, |s, w| {
                        let [first, second] = idxs else {
                            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
                        };
                        let left = s.list_element(after.clone(), first.clone(), member, w)?;
                        let right = s.list_element(after.clone(), second.clone(), member, w)?;
                        let left = Meant::answer(left, member, w)?;
                        let right = Meant::answer(right, member, w)?;
                        let mut shared = Vec::with_capacity(col.kept_unique.len());
                        for &field in &col.kept_unique {
                            let fa = s.carried_field(left.clone(), field, member, w)?;
                            let fb = s.carried_field(right.clone(), field, member, w)?;
                            shared.push(s.equal(fa, fb, at, w)?);
                        }
                        let any_shared = truths::any(shared, w);
                        let same_idx = w.equal(first.clone(), second.clone(), &int);
                        Ok(truths::then(any_shared, &same_idx, w))
                    })
                }))
            }
            KeptCollectionKind::Set { .. } => {
                let over = w.over_collection(after.clone(), sort);
                let member_sort = self.sort_of(member, w)?;
                Ok(w.every(over, 2, &mut |w, pair| {
                    self.in_member_truth(&scope, &[], w, |s, w| {
                        let [a_val, b_val] = pair else {
                            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
                        };
                        let a = Meant::answer(a_val.clone(), member, w)?;
                        let b = Meant::answer(b_val.clone(), member, w)?;
                        let mut shared = Vec::with_capacity(col.kept_unique.len());
                        for &field in &col.kept_unique {
                            let fa = s.carried_field(a.clone(), field, member, w)?;
                            let fb = s.carried_field(b.clone(), field, member, w)?;
                            shared.push(s.equal(fa, fb, at, w)?);
                        }
                        let any_shared = truths::any(shared, w);
                        let same_val = w.equal(a_val.clone(), b_val.clone(), &member_sort);
                        Ok(truths::then(any_shared, &same_val, w))
                    })
                }))
            }
            KeptCollectionKind::Map { .. } => Ok(w.truth_of(true)),
        }
    }

    fn has_unstated_refined_field(
        &mut self,
        end: EndStep<'m>,
        col: &KeptCollection,
        member: TyId,
    ) -> bool {
        let Ok(fields) = self.fields_of(member) else {
            return false;
        };
        fields.into_iter().any(|field| {
            !col.kept_fields.iter().any(|p| p.as_ref() == [field])
                && !is_stated_member_field(end, col, field)
                && self
                    .field_ty(field, member)
                    .is_ok_and(|fty| !self.model.signed().asks(fty).is_empty())
        })
    }

    fn unstated_record_field_types(
        &mut self,
        end: EndStep<'m>,
        col: &KeptCollection,
        record: &Meant<'m, W>,
        member: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let Ok(fields) = self.fields_of(member) else {
            return Ok(w.truth_of(true));
        };
        let mut all = Vec::new();
        for field in fields {
            if col.kept_fields.iter().any(|p| p.as_ref() == [field])
                || is_stated_member_field(end, col, field)
            {
                continue;
            }
            let fty = self.field_ty(field, member)?;
            if self.model.signed().asks(fty).is_empty() {
                continue;
            }
            let fval = self.carried_field(record.clone(), field, member, w)?;
            let holds = self.says_all(&fval, fty, at, w)?.into_truth(w)?;
            all.push(holds);
        }
        Ok(truths::all(all, w))
    }

    /// For a per-instance machine whose state outlives the lifespan (not in `starting_machines`),
    /// still applies any start-outcome rules scoped to it (e.g. for non-kept fields) to each
    /// member of its collection at `end_at`.
    fn end_kept_machine_rules(
        &mut self,
        end: EndStep<'m>,
        machine: MachineRef<'m>,
        (before_end, end_at): (Moment, Moment),
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) {
        let of_machine = |rule: RuleId| {
            opened_rule(self.model, rule)
                .ok()
                .filter(|c| self.model.rule_machine(*c) == Some(machine.declared().id()))
        };
        let mut says: Vec<_> = end.says().iter().copied().filter_map(of_machine).collect();
        if let EndMay::Only(nth) = self.end_may
            && let Some(c) = end.allows().get(nth).copied().and_then(of_machine)
        {
            says.push(c);
        }
        if says.is_empty() {
            return;
        }
        let applied = self.of_each_instance_at(
            machine,
            end_at,
            |s, one, w| {
                let instance = Instance {
                    place: machine.any_member(),
                    value: Some(one),
                };
                let mut all = Vec::with_capacity(says.len());
                for &contract in &says {
                    let head = Opening {
                        instance: instance.clone(),
                        ..s.head().over(Opens::Goal, (before_end, Some(end_at)))
                    };
                    all.push(s.framed(head, Vec::new(), |s| s.implied(contract, w))?);
                }
                Ok(truths::all(all, w))
            },
            w,
        );
        parts.push((GivenOf::Step, applied));
    }

    /// Applies the lifespan-end state rules and initial-state default for `machine`:
    /// where no start rule states `machine`'s state (or its collection), `machine`
    /// starts in an initial state.
    fn end_machine_defaults(
        &mut self,
        end: EndStep<'m>,
        machine: MachineRef<'m>,
        (before_end, end_at): (Moment, Moment),
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) {
        let state_atom = Atom::held(machine.state(), end_at);
        let state_stated = self.stated_truth(&state_atom, w);
        let col_stated = match machine.collection() {
            Some(each) => self.stated_truth(&Atom::held(each, end_at), w),
            None => Some(w.truth_of(false)),
        };
        if let (Some(st), Some(col)) = (state_stated, col_stated.clone()) {
            let stated = truths::either(st, &col, w);
            if !is_known(&stated, true, w) {
                let first = self
                    .one_initial_at(machine, end_at, w)
                    .map(|init| truths::either(stated, &init, w));
                parts.push((GivenOf::Step, first));
            }
        }
        if machine.collection().is_some()
            && let Some(col) = col_stated
            && !is_known(&col, true, w)
        {
            let all = self
                .end_collection_states(end, machine, (before_end, end_at), w)
                .map(|holds| truths::either(col, &holds, w));
            parts.push((GivenOf::Step, all));
        }
    }

    /// For a per-instance machine, applies any start-outcome rules scoped to `machine`
    /// to each member of its collection at `end_at`, defaulting each member to an
    /// initial state where none of those rules states `machine.state()`.
    fn end_collection_states(
        &mut self,
        end: EndStep<'m>,
        machine: MachineRef<'m>,
        (before_end, end_at): (Moment, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let of_machine = |rule: RuleId| {
            opened_rule(self.model, rule)
                .ok()
                .filter(|c| self.model.rule_machine(*c) == Some(machine.declared().id()))
                .map(|c| (rule, c))
        };
        let mut says: Vec<_> = end.says().iter().copied().filter_map(of_machine).collect();
        let allows: Vec<_> = match self.end_may {
            EndMay::Normal => end
                .allows()
                .iter()
                .copied()
                .filter_map(of_machine)
                .collect(),
            EndMay::None => Vec::new(),
            EndMay::Only(nth) => {
                if let Some(pair) = end.allows().get(nth).copied().and_then(of_machine) {
                    says.push(pair);
                }
                Vec::new()
            }
        };
        if says.is_empty() && allows.is_empty() {
            return self.in_initial_at(machine, end_at, w);
        }
        let doer = machine.doer();
        let state_place = machine.state().clone();
        self.of_each_instance_at(
            machine,
            end_at,
            |s, one, w| {
                let instance = Instance {
                    place: machine.any_member(),
                    value: Some(one.clone()),
                };
                let mut all = Vec::with_capacity(says.len() + 1);
                let mut call_rules = Vec::with_capacity(says.len() + allows.len());
                for &(rule, contract) in &says {
                    let head = Opening {
                        instance: instance.clone(),
                        ..s.head().over(Opens::Goal, (before_end, Some(end_at)))
                    };
                    all.push(s.framed(head.clone(), Vec::new(), |s| s.implied(contract, w))?);
                    call_rules.push(s.rule_of_call((rule, contract), head, Vec::new()));
                }
                for &(rule, contract) in &allows {
                    let head = Opening {
                        instance: instance.clone(),
                        ..s.head().over(Opens::Goal, (before_end, Some(end_at)))
                    };
                    call_rules.push(s.rule_of_call((rule, contract), head, Vec::new()));
                }
                let stated = s.rules_state_place(&call_rules, &doer, &state_place, w)?;
                if !is_known(&stated, true, w) {
                    let mut held = one;
                    for part in machine.state().path() {
                        let field = part
                            .field()
                            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
                        let holder = held.ty;
                        held = s.carried_field(held, field, holder, w)?;
                    }
                    let init = s.is_initial(machine, &held, w)?;
                    all.push(truths::either(stated, &init, w));
                }
                Ok(truths::all(all, w))
            },
            w,
        )
    }

    /// What the start-outcome rules of `end` ask (that the outcome stated by `:=` / `:∈` meets
    /// all rules of the start, defaulting unstated machine states to their initial state).
    fn end_asked(
        &mut self,
        end: EndStep<'m>,
        before_end: Moment,
        nth: Option<usize>,
        w: &mut W,
    ) -> CallAsked<'m, W> {
        let rule_of = |s: &Self, rule: RuleId| {
            let contract = opened_rule(s.model, rule)?;
            let moments = (before_end, Some(Moment::After));
            let frame = Opening {
                instance: s.standing_of(contract),
                ..s.head().over(Opens::Callee, moments)
            };
            Ok(s.rule_of_call((rule, contract), frame, Vec::new()))
        };
        let must = end
            .says()
            .iter()
            .map(|&rule| rule_of(self, rule))
            .collect::<Result<Vec<_>, Why>>()?;
        let may = end
            .allows()
            .iter()
            .map(|&rule| rule_of(self, rule))
            .collect::<Result<Vec<_>, Why>>()?;
        let mut otherwise = Vec::new();
        for machine in end.starting_machines() {
            if let Some(state) = machine.initial_states().into_iter().next() {
                let is = self.fin(state.id(), machine.state_ty())?;
                let is = self.value(is, w)?;
                otherwise.push((Atom::held(machine.state(), Moment::After), is));
            }
        }
        let outcome = Outcome {
            to: Moment::After,
            otherwise,
            typing: Typing::Every,
            ever_stated: end.stated().clone(),
        };
        let mut beside = |_: &mut Self, _: &mut W| Vec::new();
        self.own_asked((must, may), nth, outcome, &mut beside, w)
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, EndStep<'m>>> {
    /// That this lifespan end step leaves `machine` (or a member of its collection)
    /// in `state` at `Moment::After`, assuming `end.says()` (and `end.allows()[nth]`
    /// when `may_nth` is `Some(nth)`).
    pub fn end_enters(
        &mut self,
        machine: MachineRef<'m>,
        state: State<'m>,
        may_nth: Option<usize>,
        w: &mut W,
    ) -> W::Truth {
        let end = self.over.of;
        self.end_may = match may_nth {
            None => EndMay::None,
            Some(nth) => EndMay::Only(nth),
        };
        let was_recording = std::mem::replace(&mut self.recording, false);
        self.ensure_taking(w);
        self.end_may = EndMay::Normal;
        self.pending_held.clear();
        self.recording = was_recording;
        let taken = truths::any(
            self.given
                .takings()
                .iter()
                .map(|t| t.holds.clone())
                .collect(),
            w,
        );
        let entered = (|| -> Truthful<'m, W> {
            let stated_col = machine
                .collection()
                .is_some_and(|each| end.stated().touches(|p| p.meets(each)));
            if stated_col {
                let one = machine.any_member();
                let member = self.is_member(machine, (&one, Moment::After), w)?;
                let state_place = one.under(machine.state().path());
                let held = self.atom(
                    &Atom::held(&state_place, Moment::After),
                    machine.state_ty(),
                    machine.at(),
                    w,
                )?;
                let is = self.fin(state.id(), held.ty)?;
                let eq = self.equal(held, is, machine.at(), w)?;
                Ok(truths::both(member, &eq, w))
            } else {
                let held = self.state_meant(machine, Moment::After, w)?;
                let is = self.fin(state.id(), held.ty)?;
                self.equal(held, is, machine.at(), w)
            }
        })();
        let holds = entered.map(|entered| truths::both(taken, &entered, w));
        self.truth_or_failed(holds, w)
    }
}
