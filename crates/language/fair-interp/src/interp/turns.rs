//! The calls the rules of a body name. A rule only states, so each such call
//! is a fact of the whole body: it finds what the body finds and leaves what
//! the body leaves, and no order between two of them is said. A `do` list
//! alone says one, so the calls of the `do` list of a call so named are made
//! one after another, and the state each leaves is a moment of its own.

use fair_names::symbols::{Doer, Group as _, ValueId};
use fair_sema::model::effects::Touch;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, PlaceAt, Reach};
use fair_sema::model::{EffectCalls, Modelled};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, Callee, Passed};
use fair_value::EvalValue;

use crate::moment::Moment;

use super::atom::{Atom, AtomOf};
use super::case::call_shown;
use super::gave::OfCall;
use super::handles::{AtTypes, GivenOf, Why};
use super::machine::opened_rule;
use super::readback::Clash;
use super::session::{MadeAt, NamedCall, Session, Truthful, TypesAre};
use super::step::{Argued, Called, Parts};
use super::theory::{Theory, World};
use super::truths::{self, both, is_known, then};

/// The stretch of a step that a call of the `do` list of a call a rule names
/// takes.
pub(super) struct Turn<T> {
    /// The moment it is made at.
    from: Moment,
    callee: Callee,
    writes: Reach,
    /// Where it is made.
    holds: T,
}

/// Two calls that the rules of one body name, of which one writes a place the
/// other reads or writes: what the body leaves depends on which is made first.
pub(super) struct Unordered<'m, W: Theory<'m>> {
    pub(super) calls: [MadeAt<'m, W>; 2],
    /// A place whose value depends on it.
    pub(super) place: Option<Place>,
    /// Where both are made, and are not one call named twice.
    pub(super) clash: Truthful<'m, W>,
}

impl<'m, W: World<'m>> Unordered<'m, W> {
    /// The two calls and the place, as a finding names them.
    pub(super) fn said(&self, model: &'m Modelled) -> Clash<'m> {
        Clash {
            calls: self.calls.each_ref().map(|made| {
                let values = made.args.iter().map(|arg| {
                    let value = arg.as_ref().ok()?.whole()?.clone();
                    value.leave().ok()
                });
                let values: Option<Vec<EvalValue>> = values.collect();
                let of = made.callee.symbol();
                call_shown(
                    AtTypes::any(of),
                    &values.unwrap_or_default(),
                    model.signed(),
                )
            }),
            place: self.place.clone().map(|place| PlaceAt::new(model, place)),
        }
    }
}

/// What the calls of a `do` list leave, once each is made.
pub(super) struct Done {
    pub(super) last: Moment,
    pub(super) writes: Reach,
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The call of a named call's `do` list that leaves `moment`.
    fn turn(&self, moment: Moment) -> Option<&Turn<W::Truth>> {
        let Moment::Turn(nth) = moment else {
            return None;
        };
        self.turns.get(usize::try_from(nth).ok()?)
    }

    /// The moment of the step before `moment`.
    pub(super) fn moment_before(&self, moment: Moment) -> Moment {
        match (self.turn(moment), self.plan()) {
            (Some(turn), _) => turn.from,
            (None, Some(plan)) => plan.before(moment),
            (None, None) => Moment::Before,
        }
    }

    /// What the stretch of the step that ends at `moment` does to `place`.
    pub(super) fn does_to(&self, moment: Moment, place: &Place) -> Frame {
        match (self.turn(moment), self.plan()) {
            (Some(turn), _) => turn.writes.changes(place),
            (None, Some(plan)) => plan.frame(moment, place),
            (None, None) => Frame::Kept,
        }
    }

    /// Whether that stretch writes only places strictly below `place`.
    pub(super) fn writes_below(&self, moment: Moment, place: &Place) -> bool {
        match (self.turn(moment), self.plan()) {
            (Some(turn), _) => !turn.writes.touches(|one| one.holds(place)),
            (None, Some(plan)) => plan.below(moment, place),
            (None, None) => false,
        }
    }

    /// What is called in that stretch, where a call takes it.
    pub(super) fn writer(&self, moment: Moment) -> Option<Callee> {
        let turn = self.turn(moment).map(|turn| turn.callee);
        turn.or_else(|| self.plan()?.writer(moment))
    }

    /// Where the call that takes that stretch is made: none for one the step
    /// always makes.
    pub(super) fn made_where(&self, moment: Moment) -> Option<W::Truth> {
        self.turn(moment).map(|turn| turn.holds.clone())
    }

    /// Whether every stretch after `from`, up to the one that ends at `to`,
    /// keeps `place`. True where `to` is not after `from`.
    pub(super) fn kept_between(&self, from: Moment, to: Moment, place: &Place) -> bool {
        let mut is_kept = true;
        let mut at = to;
        while at != from {
            if at.is_before() {
                return true;
            }
            is_kept &= self.does_to(at, place).kept();
            at = self.moment_before(at);
        }
        is_kept
    }

    /// `made`, a call the frame on top names, as it is made where `holds` in
    /// the body read from the first of `moments` to the second.
    pub(super) fn named_call(
        &self,
        made: MadeAt<'m, W>,
        (holds, types): (W::Truth, TypesAre<'m, W>),
        places: Vec<Option<Atom>>,
        moments: (Moment, Moment),
    ) -> NamedCall<'m, W> {
        let places: Vec<Option<Atom>> = places
            .into_iter()
            .enumerate()
            .map(|(nth, place)| {
                place.or_else(|| {
                    let id = made
                        .args
                        .get(nth)?
                        .as_ref()
                        .ok()?
                        .declared
                        .and_then(ValueId::of)
                        .filter(|id| self.model.is_held_value(*id))?;
                    Some(Atom::of(AtomOf::Held(self.model.root(id), moments.0)))
                })
            })
            .collect();
        let given: Vec<Option<Place>> = (places.iter())
            .map(|atom| atom.as_ref().and_then(Atom::place))
            .collect();
        let call = (made.callee, made.site.at);
        let doer = &self.head().instance.place;
        let (mut writes, mut touches) = self.model.call_reach(call, doer, &given);
        // An op a flow carries reads the state of the component that takes it,
        // and writes what its serving rules write.
        if let Some(served) = self.served_call(made.callee) {
            touches.reads.clear();
            writes.join(served.writes);
        }
        NamedCall {
            made,
            holds,
            moments,
            types,
            places,
            writes,
            touches,
            by_do: false,
            excludes: self.excluded_sites.clone(),
        }
    }

    /// What `one` is given: an argument it writes is the place it names, and
    /// each other is the value the rule that names the call reads.
    pub(super) fn argued(&self, one: &NamedCall<'m, W>) -> Vec<Argued<'m, W>> {
        let callee = one.made.callee;
        let passes = callee.passes(self.model.signed().sigs());
        let passes = passes.unwrap_or_default();
        let each = one.made.args.iter().zip(&one.places).enumerate();
        let argued = each.map(|(nth, (value, place))| {
            let is_written = |to: &Passed| self.model.writes_given(callee, *to);
            let is_place = one.by_do || passes.get(nth).is_some_and(is_written);
            Argued {
                value: value.clone(),
                place: place.clone().filter(|_| is_place),
                omitted: None,
            }
        });
        argued.collect()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// How many calls the rules read so far name.
    pub(super) fn named_len(&self) -> usize {
        self.layers().map(|layer| layer.named.len()).sum()
    }

    /// Gives what each call says that the rules of a body name, from the
    /// `from`th named: they are the rules read since.
    pub(super) fn named_calls(&mut self, from: usize, parts: &mut Parts<'m, W>, w: &mut W) {
        let named = self.layers().flat_map(|layer| &layer.named).skip(from);
        // A rule read again names the same calls again.
        let mut each: Vec<NamedCall<'m, W>> = Vec::new();
        for one in named {
            if each.iter().all(|other| other.made.site != one.made.site) {
                each.push(one.clone());
            }
        }
        // Of two that no order is said of, neither says anything where both are made.
        let mut alone: Vec<Truthful<'m, W>> = vec![Ok(w.truth_of(true)); each.len()];
        for nth in 0..each.len() {
            for other in 0..nth {
                let Some(unordered) = self.unordered(&each[other], &each[nth], w) else {
                    continue;
                };
                for one in [other, nth] {
                    alone[one] = alone[one].clone().and_then(|alone| {
                        let not = w.not(unordered.clash.clone()?);
                        Ok(both(alone, &not, w))
                    });
                    self.note_unsettled(each[one].moments.1, &each[one].writes);
                }
                self.unordered.push(unordered);
            }
        }
        for (mut one, alone) in each.into_iter().zip(alone) {
            match alone {
                Ok(alone) => {
                    one.holds = both(one.holds, &alone, w);
                    self.call_says(&one, one.moments, parts, w);
                }
                Err(why) => parts.push((GivenOf::Step, Err(why))),
            }
        }
    }

    /// Where the order of `one` and `other` changes what the design states:
    /// both are made, are not one call named twice, and one writes a thing that
    /// the other, of which some rule says what it does, reads or writes. None
    /// where that is nowhere.
    fn unordered(
        &mut self,
        one: &NamedCall<'m, W>,
        other: &NamedCall<'m, W>,
        w: &mut W,
    ) -> Option<Unordered<'m, W>> {
        let (mut place, mut meet) = (None, Vec::new());
        for (writer, met) in [(one, other), (other, one)] {
            if !self.model.states_what_does(met.made.callee) {
                continue;
            }
            let written = met.touches.writes.iter().map(|touched| (touched, true));
            let read = met.touches.reads.iter().map(|touched| (touched, false));
            let touched: Vec<_> = written.chain(read).collect();
            for written in &writer.touches.writes {
                for (touched, is_written) in &touched {
                    let is_one = match (written, touched) {
                        (Touch::At(written), Touch::At(touched)) => {
                            let is_one = written.meets(touched);
                            place = place.or_else(|| is_one.then(|| written.clone()));
                            Ok(w.truth_of(is_one))
                        }
                        (Touch::Given(one), Touch::Given(other)) => {
                            let of = [(&writer.made, *one), (&met.made, *other)];
                            self.is_one_thing(of, *is_written, w)
                        }
                        (Touch::Given(nth), Touch::At(place)) => {
                            let is_named = self.names_thing(&writer.made, *nth);
                            Ok(w.truth_of(is_named == place.is_stored()))
                        }
                        (Touch::At(place), Touch::Given(nth)) => {
                            let is_named = self.names_thing(&met.made, *nth);
                            let may_be = is_named == place.is_stored();
                            Ok(w.truth_of(may_be && (is_named || *is_written)))
                        }
                        (Touch::Somewhere, _) | (_, Touch::Somewhere) => Ok(w.truth_of(true)),
                    };
                    meet.push(is_one);
                }
            }
        }
        let meet = meet.into_iter().collect::<Result<Vec<_>, Why>>();
        let meet = meet.map(|meet| truths::any(meet, w));
        if matches!(&meet, Ok(meet) if is_known(meet, false, w)) {
            return None;
        }
        let clash = meet.and_then(|meet| Ok(both(self.both_made(one, other, w)?, &meet, w)));
        if matches!(&clash, Ok(clash) if is_known(clash, false, w)) {
            return None;
        }
        Some(Unordered {
            calls: [one.made.clone(), other.made.clone()],
            place,
            clash,
        })
    }

    /// Whether what `made` gives as its argument of that number names a file or
    /// another thing of the store, where any other value is of the state.
    fn names_thing(&self, made: &MadeAt<'m, W>, nth: usize) -> bool {
        let ty = made.types.get(nth);
        ty.is_some_and(|ty| self.model.signed().names_things(*ty))
    }

    /// That what the first of two calls writes as its argument of that number
    /// is what the second is given as its own, `is_written` being whether the
    /// second writes it.
    fn is_one_thing(
        &mut self,
        [(one, nth), (other, other_nth)]: [(&MadeAt<'m, W>, usize); 2],
        is_written: bool,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let named = [
            self.names_thing(one, nth),
            self.names_thing(other, other_nth),
        ];
        let (Some(given), Some(met)) = (one.args.get(nth), other.args.get(other_nth)) else {
            return Ok(w.truth_of(true));
        };
        let (given, met) = (given.clone()?, met.clone()?);
        let is_one_type = given.ty == met.ty;
        match self.equal(given, met, one.site.at, w) {
            // A path may name a file, and of two calls of one callee two types
            // are two things.
            Err(_) if !is_one_type => {
                let may_be = named[0] == named[1] && (named[0] || is_written);
                Ok(w.truth_of(may_be && one.callee != other.callee))
            }
            is_one => is_one,
        }
    }

    /// That `one` and `other` are both made, and are not one call named twice.
    fn both_made(
        &mut self,
        one: &NamedCall<'m, W>,
        other: &NamedCall<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        if one.excludes.contains(&other.made.site) || other.excludes.contains(&one.made.site) {
            return Ok(w.truth_of(false));
        }
        let made = both(one.holds.clone(), &other.holds, w);
        if one.made.callee != other.made.callee || is_known(&made, false, w) {
            return Ok(made);
        }
        let at = other.made.site.at;
        let mut alike = Vec::with_capacity(one.places.len());
        for (one, other) in self.argued(one).into_iter().zip(self.argued(other)) {
            alike.push(match (one.place, other.place) {
                (Some(one), Some(other)) => w.truth_of(one == other),
                _ => self.equal(one.value?, other.value?, at, w)?,
            });
        }
        let alike = truths::all(alike, w);
        let differ = w.not(alike);
        Ok(both(made, &differ, w))
    }

    /// Gives what `one` says, made at the first of `moments` and leaving the
    /// second: what each call of its `do` list says, then its rules, then each
    /// call they name.
    pub(super) fn call_says(
        &mut self,
        one: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) {
        let layer: &'m Modelled = self.model;
        let callee = one.made.callee;
        // Doers that call each other are an error of their own: what their
        // rules name says nothing more here.
        if (callee.doer()).is_some_and(|doer| layer.is_recursive(doer.into())) {
            return;
        }
        let argued = self.argued(one);
        let done = self.does(one, &argued, moments, w, |s, call, moments, w| {
            s.call_says(call, moments, parts, w);
        });
        let mut done_writes = None;
        match done {
            Ok(Some(done)) => {
                let is_made = is_known(&one.holds, true, w);
                for stays in self.stay(&done, (moments.1, one.made.site.at), is_made, w) {
                    let stays = stays.map(|stays| then(one.holds.clone(), &stays, w));
                    parts.push((GivenOf::Step, stays));
                }
                done_writes = Some(done.writes);
            }
            Ok(None) => {}
            Err(why) => parts.push((GivenOf::Step, Err(why))),
        }
        let site = &one.made.site;
        for place in done_writes.iter().filter_map(|w| w.places()).flatten() {
            self.note_stated_place(Atom::held(place, moments.1), one.holds.clone());
        }
        let call = (callee, site.at, &one.places[..]);
        self.note_call_ends(moments.1, call, &one.writes, &one.holds);
        let first = self.named_len();
        let mut said: Parts<'m, W> = Vec::new();
        let mut rules: Vec<Called<'m, W>> = Vec::new();
        let served_rules = self
            .served_call(callee)
            .map_or_default(|served| served.rules);
        let callee_rules = layer.footprint(callee).rules();
        for &rule in callee_rules.iter().chain(&served_rules) {
            let there = truths::Reach::Opening(one.holds.clone());
            let holds = self.reached_by(there, w, |s, w| {
                let contract = opened_rule(s.model, rule)?;
                let (head, bound) =
                    s.call_rule_frame(callee, contract, (site, &argued, &one.types), moments)?;
                rules.push(Called {
                    rule,
                    given: GivenOf::Rule(rule, Some(site.at)),
                    run: head.run.clone(),
                    types: one.types.clone(),
                    bound: bound.clone(),
                    moments,
                    gave_of: OfCall::first(),
                    instance: None,
                });
                if is_known(&one.holds, true, w) {
                    s.find_left((rule, contract), (&head, &bound), w);
                }
                s.rule_in(contract, (head, bound), w)
            });
            if holds.is_err() {
                self.note_unread_call_rules(moments.1, (callee, site.at, &one.places), [rule]);
            }
            said.push((GivenOf::Rule(rule, Some(site.at)), holds));
        }
        self.reached_by(truths::Reach::Opening(one.holds.clone()), w, |s, w| {
            s.answered(
                (callee, None, site),
                (&argued, &one.types),
                moments,
                (&mut said, &mut rules),
                w,
            );
            let may_ids = s.may_rule_ids(callee);
            match s.build_may_rules((callee, site), (&argued, &one.types), moments, w) {
                Ok(may) => {
                    for rule in &may {
                        s.collect_may_rule(rule, w);
                    }
                }
                Err(_) => {
                    s.note_unread_call_rules(moments.1, (callee, site.at, &one.places), may_ids);
                }
            }
        });
        for (given, holds) in said {
            let holds = holds.map(|holds| then(one.holds.clone(), &holds, w));
            parts.push((given, holds));
        }
        let rules = rules.into_iter().map(|rule| (rule, one.holds.clone()));
        self.named_rules.extend(rules);
        self.named_calls(first, parts, w);
    }

    /// Makes each call of the `do` list of `one`, given `argued`, in order from
    /// the first of the moments of `one`, and gives each to `each` with the
    /// moments it is made at and leaves. None where it has no such list.
    pub(super) fn does(
        &mut self,
        one: &NamedCall<'m, W>,
        argued: &[Argued<'m, W>],
        (from, to): (Moment, Moment),
        w: &mut W,
        mut each: impl FnMut(&mut Self, &NamedCall<'m, W>, (Moment, Moment), &mut W),
    ) -> Result<Option<Done>, Why> {
        let layer: &'m Modelled = self.model;
        let Some(doer) = one.made.callee.doer() else {
            return Ok(None);
        };
        let calls = match layer.effect_calls(doer) {
            EffectCalls::None => return Ok(None),
            EffectCalls::Open(why) => vec![Err(why)],
            EffectCalls::Calls(calls) => calls,
        };
        let mut done = Done {
            last: from,
            writes: Reach::NOTHING,
        };
        for call in calls {
            // An entry that is no call to read may write every place.
            let (call, writes) = match call {
                Ok((_, call)) => {
                    let call = self.call_done((one, argued), (doer, call), (done.last, to), w)?;
                    let writes = call.writes.clone();
                    (Some(call), writes)
                }
                Err(why) => (None, Reach::all(why)),
            };
            let nth = u32::try_from(self.turns.len()).unwrap_or(u32::MAX);
            self.turns.push(Turn {
                from: done.last,
                callee: call
                    .as_ref()
                    .map_or(one.made.callee, |call| call.made.callee),
                writes: writes.clone(),
                holds: one.holds.clone(),
            });
            let left = Moment::Turn(nth);
            if let Some(call) = call {
                each(self, &call, (done.last, left), w);
            }
            done.writes.join(writes);
            done.last = left;
        }
        Ok(Some(done))
    }

    /// The call `call` of the `do` list of `doer`, as `one`, a call of `doer`
    /// given `argued`, makes it at the first of `moments`.
    fn call_done(
        &mut self,
        (one, argued): (&NamedCall<'m, W>, &[Argued<'m, W>]),
        (doer, call): (Doer, CallRef<'m>),
        moments: (Moment, Moment),
        w: &mut W,
    ) -> Result<NamedCall<'m, W>, Why> {
        let params = match self.model.bodies().open(doer) {
            Ok(Some(opened)) => opened.params(),
            Ok(None) => Box::default(),
            Err(why) => return Err(Why::Error(why.clone())),
        };
        let (mut head, bound) = self.callee_frame_of(&one.made.site, &params, argued, moments)?;
        head.types.clone_from(&one.types);
        self.framed(head, bound, |session| {
            let types = session.call_types(call.callee, call.term);
            let (argued, arg_types) = session.made_args(call, &types, moments, w)?;
            let made = MadeAt {
                callee: call.callee,
                taken: Some(one.holds.clone()),
                args: argued.iter().map(|one| one.value.clone()).collect(),
                types: arg_types,
                gives_at: session.gives_at(call.callee, &types).types,
                site: session.head().site(call.term.at()),
            };
            let places = argued.into_iter().map(|one| one.place).collect();
            let mut call = session.named_call(made, (one.holds.clone(), types), places, moments);
            call.by_do = true;
            (session.innermost_mut().made).push(call.made.clone());
            Ok(call)
        })
    }

    /// That each place the calls of a `do` list wrote holds at `to`, which the
    /// call that makes them leaves, what the last of them left there. A run
    /// finds it there where that call `is_made`.
    pub(super) fn stay(
        &mut self,
        done: &Done,
        (to, at): (Moment, NodeRef),
        is_made: bool,
        w: &mut W,
    ) -> Vec<Truthful<'m, W>> {
        let places: Vec<Place> = (done.writes.places().into_iter().flatten())
            .cloned()
            .collect();
        let each = places.iter().map(|place| {
            let (was, is) = (Atom::held(place, done.last), Atom::held(place, to));
            let Some(ty) = self.place_ty(&was) else {
                return Ok(w.truth_of(true));
            };
            let left = self.atom(&was, ty, at, w)?;
            if let Some(case) = self.case.clone().filter(|case| is_made && case.finds())
                && let Some(value) = left.whole().and_then(|value| value.clone().leave().ok())
            {
                case.leaves(vec![(is.clone(), value)]);
            }
            let is = self.atom(&is, ty, at, w)?;
            self.equal(is, left, at, w)
        });
        each.collect()
    }

    /// Whether the step may make two calls whose order changes what it leaves
    /// and is said by no `do` list.
    #[must_use]
    pub fn may_be_unordered(&self) -> bool {
        !self.unordered.is_empty()
    }

    /// Where each two such calls of the step are both made.
    pub(super) fn clashes(&mut self, w: &mut W) -> Vec<W::Truth> {
        self.ensure_taking(w);
        let each: Vec<Truthful<'m, W>> = (self.unordered.iter())
            .map(|one| one.clash.clone())
            .collect();
        each.into_iter()
            .map(|clash| self.truth_or_failed(clash, w))
            .collect()
    }

    /// That no two such calls of the step are both made.
    pub fn is_ordered(&mut self, w: &mut W) -> W::Truth {
        let any = self.clashes(w);
        let any = truths::any(any, w);
        w.not(any)
    }
}
