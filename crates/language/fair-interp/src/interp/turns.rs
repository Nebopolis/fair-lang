//! The calls the rules of a body name, and those the `do` list of a call so
//! named makes. Each is made where its rule makes it, after the one before
//! it: where one of them writes what another reads or writes, the state each
//! leaves is a moment of its own.

use std::rc::Rc;

use fair_names::symbols::Doer;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, Reach, ReachesAll};
use fair_sema::model::{EffectCalls, Modelled};
use fair_syntax::NodeRef;
use fair_terms::{Binder, CallRef, Callee, Passed, StepMade, TermRef, Viewed};

use crate::moment::Moment;

use super::atom::{Atom, Site};
use super::case::Case;
use super::handles::{GivenOf, Why};
use super::machine::opened_rule;
use super::precondition::names_calls;
use super::session::{
    Across, Framing, Interpreting, MadeAt, NamedCall, Standing, Truthful, TypesAre,
};
use super::step::{Argued, Parts, bind_result};
use super::theory::{Readout, Theory, World};
use super::truths::{self, then};

/// The stretch of a step that a call made in turn takes.
pub(super) struct Turn<T> {
    /// The moment it is made at.
    from: Moment,
    callee: Callee,
    writes: Reach,
    /// Where it is made.
    holds: T,
}

/// What a body and the calls it makes say.
pub(super) struct TurnsRead<'m, W: Theory<'m>> {
    /// What its rules say, each true where the body is not run.
    pub(super) rules: Vec<W::Truth>,
    /// Whether each of its rules was read, so that `calls` lists every call.
    pub(super) is_whole: bool,
    /// Each call it makes, after those before it.
    pub(super) calls: Vec<TurnRead<'m, W>>,
    /// Each place one writes, with where that one is made.
    pub(super) written: Vec<(Place, W::Truth)>,
    /// That each such place holds, once the body is done, what the last of
    /// the calls leaves there.
    pub(super) stays: Vec<W::Truth>,
}

/// One call a body makes.
pub(super) struct TurnRead<'m, W: Theory<'m>> {
    pub(super) call: NamedCall<'m, W>,
    pub(super) moments: (Moment, Moment),
    /// What its own body says.
    pub(super) body: Rc<TurnsRead<'m, W>>,
}

impl<'m, W: Theory<'m>> TurnsRead<'m, W> {
    pub(super) const fn new() -> Self {
        TurnsRead {
            rules: Vec::new(),
            is_whole: true,
            calls: Vec::new(),
            written: Vec::new(),
            stays: Vec::new(),
        }
    }

    /// What its calls say, and what the body holds once they are made.
    pub(super) fn left(&self) -> Vec<W::Truth> {
        self.said_by(self.calls.len())
    }

    /// What is known where the `nth` of its calls is made, if its rules hold.
    pub(super) fn before(&self, nth: usize) -> Vec<W::Truth> {
        let mut all = self.rules.clone();
        all.extend(self.said_by(nth));
        all
    }

    fn said_by(&self, count: usize) -> Vec<W::Truth> {
        let mut all = self.stays.clone();
        for one in self.calls.iter().take(count) {
            all.extend(one.body.before(one.body.calls.len()));
        }
        all
    }
}

/// Which side of each `∨` and which member of each `∃` that names calls one
/// reading of a body takes: the calls it names there are made, and no other of
/// the `∨` or the `∃`.
#[derive(Default)]
pub(super) struct Choices {
    /// Each `∨`, and each `∃` at each member, as the reading met it, with
    /// whether its left side, or that member, is taken.
    each: Vec<(Site, bool)>,
}

impl Choices {
    /// Whether the left side of the `∨`, or the member of the `∃`, at `site` is
    /// taken.
    fn takes(&mut self, site: Site) -> bool {
        if let Some((_, taken)) = self.each.iter().find(|(one, _)| *one == site) {
            return *taken;
        }
        self.each.push((site, true));
        true
    }

    /// The choices of the next reading: none after the last.
    pub(super) fn next(mut self) -> Option<Choices> {
        while let Some((site, taken)) = self.each.pop() {
            if taken {
                self.each.push((site, false));
                return Some(self);
            }
        }
        None
    }
}

/// The member of an `∃` that a reading takes.
pub(super) enum Taken<F> {
    /// The body is read in this frame.
    Member(F),
    /// It takes none, so the `∃` does not hold.
    Nothing,
}

impl<F> Taken<F> {
    /// The frame of the member taken.
    pub(super) fn member(self) -> Option<F> {
        match self {
            Taken::Member(frame) => Some(frame),
            Taken::Nothing => None,
        }
    }
}

/// What a body does before the calls its rules name are made: the moment its
/// `do` list leaves, what that writes, and which of it they may write again.
struct Done {
    last: Moment,
    writes: Reach,
    again: Vec<Place>,
}

impl<'m, W: Theory<'m>> NamedCall<'m, W> {
    /// Whether the order in which it and `other` are made changes what either
    /// reads or leaves.
    fn meets(&self, other: &Self) -> bool {
        self.writes.meets(&other.writes)
            || self.writes.meets(&other.reads)
            || self.reads.meets(&other.writes)
    }
}

/// Whether `w` knows `truth` to be `known`.
fn is_known<'m, W: World<'m>>(truth: &W::Truth, known: bool, w: &W) -> bool {
    matches!(w.answered_truth(truth), Readout::Known(is) if is == known)
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The call made in turn that leaves `moment`.
    fn turn(&self, moment: Moment) -> Option<&Turn<W::Truth>> {
        let Moment::Turn(nth) = moment else {
            return None;
        };
        self.turns.get(usize::try_from(nth).ok()?)
    }

    /// Whether this reading of its body takes the left side of the `∨` at `t`:
    /// none where it names no call, or no choice is read.
    pub(super) fn takes_left(&mut self, t: TermRef<'m>) -> Option<bool> {
        let model = self.model;
        self.choices.as_ref().filter(|_| names_calls(model, t))?;
        let site = self.head().site(t.at());
        Some(self.choices.as_mut()?.takes(site))
    }

    /// The member that this reading takes of those the `∃` of `t` lists: none
    /// where it lists none or names no call, or no choice is read.
    pub(super) fn member_taken(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        w: &mut W,
    ) -> Result<Option<Taken<Framing<'m, W>>>, Why> {
        if self.choices.is_none() || !names_calls(self.model, t) {
            return Ok(None);
        }
        let Some(frames) = self.listed_frames(t, binder, w)? else {
            return Ok(None);
        };
        for (head, bound) in frames {
            let site = head.site(t.at());
            if (self.choices.as_mut()).is_some_and(|choices| choices.takes(site)) {
                return Ok(Some(Taken::Member((head, bound))));
            }
        }
        Ok(Some(Taken::Nothing))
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
        let given: Vec<Option<Place>> = (places.iter())
            .map(|atom| atom.as_ref().and_then(Atom::place))
            .collect();
        let call = (made.callee, made.site.at);
        let doer = &self.head().instance.place;
        let (reads, writes) = self.model.call_reach(call, doer, &given);
        let is_op = matches!(made.callee, Callee::Made(StepMade::Op(_)));
        NamedCall {
            made,
            holds,
            moments,
            types,
            places,
            // An op a flow carries reads the state of the component that takes it.
            reads: if is_op { Reach::NOTHING } else { reads },
            writes,
            by_do: false,
        }
    }
}

impl<'m, W: World<'m>, H> Interpreting<'m, W, Across<'m, H>> {
    /// How many calls the rules read so far name.
    pub(super) fn named_len(&self) -> usize {
        self.layers().map(|layer| layer.named.len()).sum()
    }

    fn named_since(&self, from: usize) -> Vec<NamedCall<'m, W>> {
        let each = self.layers().flat_map(|layer| &layer.named);
        each.skip(from).cloned().collect()
    }

    /// Gives what each call that a rule of a call the step makes names says
    /// where it is made, from the `from`th, and what it leaves.
    pub(super) fn named_calls(
        &mut self,
        from: usize,
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) -> TurnsRead<'m, W> {
        let plan = Rc::clone(&self.over.plan);
        let mut read = TurnsRead::new();
        let named = self.named_since(from);
        for body in named.chunk_by(|one, other| one.moments == other.moments) {
            let Some(first) = body.first() else {
                continue;
            };
            let (moments, to) = (first.moments, first.moments.1);
            let done = Done {
                last: plan.before(to),
                writes: plan.done(to),
                again: plan.written_again(to),
            };
            let at = first.made.site.at;
            self.body_calls((moments, at), body, done, (&mut *parts, &mut read), w);
        }
        read
    }

    /// Gives what each of `named` says, the calls the rules of one body name,
    /// which reads the first of `moments` and leaves the second: where the
    /// order they are made in shows, each is made from where the one before it
    /// leaves off, the first of them once the body has `done` its own.
    fn body_calls(
        &mut self,
        (moments, at): ((Moment, Moment), NodeRef),
        named: &[NamedCall<'m, W>],
        done: Done,
        (parts, read): (&mut Parts<'m, W>, &mut TurnsRead<'m, W>),
        w: &mut W,
    ) {
        // A rule read again names the same calls again.
        let mut each: Vec<&NamedCall<'m, W>> = Vec::with_capacity(named.len());
        for one in named {
            if each.iter().all(|other| other.made.site != one.made.site) {
                each.push(one);
            }
        }
        let is_in_turn = each.iter().enumerate().any(|(nth, one)| {
            done.writes.meets(&one.reads)
                || done.writes.meets(&one.writes)
                || each.iter().take(nth).any(|other| other.meets(one))
        });
        let always = w.truth_of(true);
        let again = done.again.into_iter().map(|place| (place, always.clone()));
        let mut stays: Vec<(Place, W::Truth)> = again.collect();
        let mut last = done.last;
        for one in each {
            let places = one.writes.places().into_iter().flatten();
            let writes: Vec<_> = places
                .map(|place| (place.clone(), one.holds.clone()))
                .collect();
            read.written.extend(writes.iter().cloned());
            if !is_in_turn {
                self.call_says(one, moments, (&mut *parts, &mut *read), w);
                continue;
            }
            stays.extend(writes);
            let left = self.turn_after(last, (one.made.callee, &one.writes, &one.holds));
            self.call_says(one, (last, left), (&mut *parts, &mut *read), w);
            last = left;
        }
        for (place, holds) in stays {
            let stays = self.stays(&place, (last, moments.1), (&holds, at), w);
            read.is_whole &= stays.is_ok();
            read.stays.extend(stays.clone().ok());
            parts.push((GivenOf::Step, stays));
        }
    }

    /// The moment that a call of `callee`, which writes `writes` where `holds`,
    /// leaves when it is made at `last`.
    fn turn_after(
        &mut self,
        last: Moment,
        (callee, writes, holds): (Callee, &Reach, &W::Truth),
    ) -> Moment {
        let nth = u32::try_from(self.turns.len()).unwrap_or(u32::MAX);
        self.turns.push(Turn {
            from: last,
            callee,
            writes: writes.clone(),
            holds: holds.clone(),
        });
        Moment::Turn(nth)
    }

    /// That where a call that writes `place` is made, as `holds` says, the
    /// body leaves at `to` what the last of its calls left there at `last`.
    fn stays(
        &mut self,
        place: &Place,
        (last, to): (Moment, Moment),
        (holds, at): (&W::Truth, NodeRef),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let (was, is) = (Atom::held(place, last), Atom::held(place, to));
        let Some(ty) = self.place_ty(&was) else {
            return Ok(w.truth_of(true));
        };
        let left = self.atom(&was, ty, at, w)?;
        // A run finds there what the last of them left.
        if let Some(case) = self.case.clone().filter(Case::finds)
            && is_known(holds, true, w)
            && let Some(value) = left.whole().and_then(|value| value.clone().leave().ok())
        {
            case.leaves(vec![(is.clone(), value)]);
        }
        let is = self.atom(&is, ty, at, w)?;
        let same = self.equal(is, left, at, w)?;
        Ok(then(holds.clone(), &same, w))
    }

    /// Gives what `one` says, made at the first of `moments` and leaving the
    /// second: what each call of its `do` list says, then its rules, then each
    /// call they name.
    fn call_says(
        &mut self,
        one: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        (parts, read): (&mut Parts<'m, W>, &mut TurnsRead<'m, W>),
        w: &mut W,
    ) {
        let layer: &'m Modelled = self.model;
        let callee = one.made.callee;
        // Doers that call each other are an error of their own: what their
        // rules name says nothing more here.
        if (callee.doer()).is_some_and(|doer| layer.is_recursive(doer.into())) {
            read.is_whole = false;
            return;
        }
        let argued = self.argued(one);
        let mut body = TurnsRead::new();
        let done = self.does(one, &argued, moments, (&mut *parts, &mut body), w);
        let first = self.named_len();
        let site = &one.made.site;
        let mut said: Parts<'m, W> = Vec::new();
        for rule in layer.footprint(callee).rules() {
            let there = truths::Reach::Opening(one.holds.clone());
            let holds = self.reached_by(there, w, |s, w| {
                let contract = opened_rule(s.model, *rule)?;
                let (mut head, mut bound) =
                    s.callee_frame_of(site, &contract.params(), &argued, moments)?;
                head.types.clone_from(&one.types);
                bind_result(contract, site, &mut bound);
                if is_known(&one.holds, true, w) {
                    s.find_left(contract, (&head, &bound), w);
                }
                s.rule_in(contract, (head, bound), w)
            });
            said.push((GivenOf::Rule(*rule, Some(site.at)), holds));
        }
        let mut unasked = Vec::new();
        self.answered(
            (callee, None, site),
            (&argued, &one.types),
            moments,
            (&mut said, &mut unasked),
            w,
        );
        for (given, holds) in said {
            let holds = holds.map(|holds| then(one.holds.clone(), &holds, w));
            body.is_whole &= holds.is_ok();
            body.rules.extend(holds.clone().ok());
            parts.push((given, holds));
        }
        let mut named = self.named_since(first);
        named.retain(|call| call.moments == moments);
        self.body_calls((moments, site.at), &named, done, (parts, &mut body), w);
        read.calls.push(TurnRead {
            call: one.clone(),
            moments,
            body: Rc::new(body),
        });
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
            }
        });
        argued.collect()
    }

    /// Gives what each call of the `do` list of `one` says, made in order from
    /// the first of the moments of `one`.
    fn does(
        &mut self,
        one: &NamedCall<'m, W>,
        argued: &[Argued<'m, W>],
        (from, to): (Moment, Moment),
        (parts, read): (&mut Parts<'m, W>, &mut TurnsRead<'m, W>),
        w: &mut W,
    ) -> Done {
        let layer: &'m Modelled = self.model;
        let calls = match (one.made.callee.doer()).map(|doer| (doer, layer.effect_calls(doer))) {
            None | Some((_, EffectCalls::None)) => Vec::new(),
            Some((_, EffectCalls::Open(why))) => vec![Err(why)],
            Some((doer, EffectCalls::Calls(calls))) => (calls.into_iter())
                .map(|call| call.map(|(_, call)| (doer, call)))
                .collect(),
        };
        let mut done = Done {
            last: from,
            writes: Reach::NOTHING,
            again: Vec::new(),
        };
        for call in calls {
            let made = call.map(|(doer, call)| {
                self.call_done((one, argued), (doer, call), (done.last, to), w)
                    .map_err(|why| parts.push((GivenOf::Step, Err(why))))
            });
            // One that does not read may write every place.
            let (call, why) = match made {
                Ok(Ok(call)) => (call, None),
                Ok(Err(())) => {
                    let why = ReachesAll::failed(one.made.callee.symbol());
                    (one.clone(), Some(why))
                }
                Err(why) => (one.clone(), Some(why)),
            };
            let writes = why.map_or_else(|| call.writes.clone(), Reach::all);
            let places = writes.places().into_iter().flatten().cloned();
            (read.written).extend(places.map(|place| (place, call.holds.clone())));
            let left = self.turn_after(done.last, (call.made.callee, &writes, &call.holds));
            if why.is_none() {
                self.call_says(&call, (done.last, left), (&mut *parts, &mut *read), w);
            }
            done.writes.join(writes);
            done.last = left;
        }
        done.again = done
            .writes
            .places()
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        done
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
            let argued = session.made_args(call, moments, w)?;
            let made = MadeAt {
                callee: call.callee,
                taken: Some(one.holds.clone()),
                args: argued.iter().map(|one| one.value.clone()).collect(),
                types: call.args().map(TermRef::ty).collect(),
                site: session.head().site(call.term.at()),
            };
            let types = session.call_types(call.callee, call.term);
            let places = argued.into_iter().map(|one| one.place).collect();
            let mut call = session.named_call(made, (one.holds.clone(), types), places, moments);
            call.by_do = true;
            (session.innermost_mut().made).push(call.made.clone());
            Ok(call)
        })
    }
}
