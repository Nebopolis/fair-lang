//! The check of what a component holds at once, which std.load declares:
//! `load`. For each component `via load.capacity`, each flow to it brings
//! its rate × copies × tries × the limit of its ops in calls held at once,
//! and their sum stays within the capacity. A flow with no rate carries the
//! items that arrive at its sender times its fan-out, so rates carry along
//! flows. Where an op that arrives at the sender runs a function the cost
//! check weighs, the calls that function makes over the flow give its
//! fan-out: calls that grow with a factor make the flow's calls grow
//! without bound, which exhausts each capacity and quota they reach.

use std::collections::BTreeMap;

use fair_base::{Cited, CitedText, DeclaredCode, NodePath};
use fair_interp::eval::Eval;
use fair_lang_base::Rational;
use fair_names::symbols::Sym;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::lines::{AttrRef, LineRef};
use fair_syntax::NodeRef;

use crate::check::Report;
use crate::codes::LoadCode;
use crate::cost::{Handler, Handlers, Quota, Site};
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;

/// What one flow to a component brings it to hold at once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Term {
    /// The flow's sender.
    from: NodePath,
    /// The ops the flow carries, which tell it from another flow of the
    /// same sender.
    ops: Vec<NodePath>,
    /// The items the flow carries each second.
    rate: Rational,
    /// How many times each call goes out at once.
    copies: Rational,
    /// The tries of each call: one, and its retries.
    tries: Rational,
    /// The seconds a call holds the component: the most, over the ops the
    /// flow carries, of the least limit in effect on a call of it.
    hold: Rational,
    /// The calls held at once: rate × copies × tries × hold.
    load: Rational,
    /// Whether a bounded number of calls that no `load.fan_out` counts
    /// comes on top of them, so the flow's load is at least `load`.
    uncounted: bool,
}

/// Why the load a flow to a component brings is not known: the first
/// factor the check could not compute, on the flow from `from` to `to`,
/// which is the flow itself or one its rate carries from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Gap {
    from: NodePath,
    to: NodePath,
    why: Why,
}

/// The factor of a flow that the check could not compute.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Why {
    /// The flow has no rate, and no fan-out or no flow to its sender to
    /// carry one from.
    Rate,
    /// An op the flow carries has no limit, so its calls hold without bound.
    Hold { op: NodePath },
    /// An attribute in effect on the flow gives no number the check computes.
    Value {
        attr: NodePath,
        said: CitedText<Cited>,
    },
    /// A `clock.limit` in effect on an op the flow carries, or on the flow,
    /// gives no number the check computes.
    Limit {
        op: NodePath,
        said: CitedText<Cited>,
    },
    /// The factors of the flow's load pass the numbers the check computes.
    Overflow,
    /// The flow's rate rests on itself.
    Cycle,
}

impl Gap {
    fn of(line: LineRef<'_>, why: Why) -> Gap {
        Gap {
            from: line.from().path(),
            to: line.to().path(),
            why,
        }
    }
}

/// What a bounded number of calls upstream of a flow whose calls grow
/// without bound exhausts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Exhausted {
    /// The capacity of the flow's sender or receiver, with its number where
    /// the check computes one.
    Capacity {
        component: NodePath,
        most: Option<Rational>,
    },
    /// A quota the calls draw on.
    Quota(Quota),
}

/// What the load check finds of a component `via load.capacity`, or of a
/// flow whose calls grow without bound.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Load {
    /// The calls its flows bring to hold at once pass its capacity.
    Over {
        component: NodePath,
        capacity: Rational,
        total: Rational,
        terms: Vec<Term>,
    },
    /// The calls over a flow grow without bound, and reach a capacity or a
    /// quota, as `chain` says.
    Unbounded {
        from: NodePath,
        to: NodePath,
        exhausts: Vec<Exhausted>,
        chain: CitedText<Cited>,
    },
    /// A flow to it whose load is not known.
    Unknown { component: NodePath, gap: Gap },
    /// Its capacity gives no number the check computes.
    NoCapacity {
        component: NodePath,
        said: CitedText<Cited>,
    },
    /// The terms of its flows sum past the numbers the check computes.
    NoSum { component: NodePath },
    /// A flow's `load.fan_out` states a bound on calls that grow without bound.
    Conflict { from: NodePath, to: NodePath },
}

impl Found for Load {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Load::Over { .. } => LoadCode::Over,
            Load::Unbounded { .. } => LoadCode::Unbounded,
            Load::Unknown { .. } | Load::NoCapacity { .. } | Load::NoSum { .. } => {
                LoadCode::Unknown
            }
            Load::Conflict { .. } => LoadCode::Conflict,
        }
        .declared()
    }
}

fair_base::words!(Load: fair_deliver::FindingCites {
    Load::Over { component, capacity, total, terms } if terms.iter().any(|one| one.uncounted) => [
        cite(component), " holds ", text(capacity), " calls at once, and its flows bring at least ",
        text(total), each(terms, ",", |one| [then(one)]),
    ],
    Load::Over { component, capacity, total, terms } => [
        cite(component), " holds ", text(capacity), " calls at once, and its flows bring ",
        text(total), each(terms, ",", |one| [then(one)]),
    ],
    Load::Unbounded { from, to, exhausts, chain } => [
        "the calls over the flow from ", cite(from), " to ", cite(to),
        " grow without bound, so a bounded number of calls upstream exhausts each of these: ",
        each(exhausts, "; ", |one| [then(one)]), ". ", then(chain),
    ],
    Load::Unknown { component, gap } => [
        "the load the flows to ", cite(component), " bring is not known: ", then(gap),
    ],
    Load::NoCapacity { component, said } => [
        cite(component), " holds a number of calls the check does not compute, so its load is not shown to fit: ",
        then(said),
    ],
    Load::NoSum { component } => [
        "the calls the flows to ", cite(component), " bring pass the numbers the check computes, so its load is not shown to fit",
    ],
    Load::Conflict { from, to } => [
        "the load.fan_out of the flow from ", cite(from), " to ", cite(to),
        " states a bound, and the calls the cost.runs functions of its sender's ops make over it grow without bound",
    ],
});

fair_base::words!(Term: fair_deliver::FindingCites {
    Term { from, ops, rate, uncounted: true, .. } if *rate == Rational::from(0) => [
        " from ", cite(from), " over ", each(ops, ", ", |op| [cite(op)]),
        " a bounded number of calls no load.fan_out counts",
    ],
    Term { from, ops, rate, copies, tries, hold, load, uncounted: false } => [
        " from ", cite(from), " over ", each(ops, ", ", |op| [cite(op)]),
        " ", text(rate), "/s × ", text(copies), " copies × ", text(tries), " tries × ", text(hold),
        "s = ", text(load),
    ],
    Term { from, ops, rate, copies, tries, hold, load, uncounted: true } => [
        " from ", cite(from), " over ", each(ops, ", ", |op| [cite(op)]),
        " ", text(rate), "/s × ", text(copies), " copies × ", text(tries), " tries × ", text(hold),
        "s = ", text(load), " and a bounded number of calls no load.fan_out counts",
    ],
});

fair_base::words!(Exhausted: fair_deliver::FindingCites {
    Exhausted::Capacity { component, most: Some(most) } => [
        "the load.capacity of ", cite(component), ", ", text(most), " calls at once",
    ],
    Exhausted::Capacity { component, most: None } => ["the load.capacity of ", cite(component)],
    Exhausted::Quota(quota) => [then(quota)],
});

fair_base::words!(Gap: fair_deliver::FindingCites {
    Gap { from, to, why } => [
        "the flow from ", cite(from), " to ", cite(to), ": ", then(why),
    ],
});

fair_base::words!(Why: fair_deliver::FindingCites {
    Why::Rate => ["it has no load.rate, and no load.fan_out over it has a flow to its sender to carry one from"],
    Why::Hold { op } => [cite(op), " has no clock.limit, so its calls hold without bound"],
    Why::Value { attr, said } => [cite(attr), " gives no number the check computes: ", then(said)],
    Why::Limit { op, said } => [
        "a clock.limit on ", cite(op), " or on it gives no number the check computes: ", then(said),
    ],
    Why::Overflow => ["its factors pass the numbers the check computes"],
    Why::Cycle => ["its rate rests on itself"],
});

/// The calls a flow carries.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Rate {
    /// The items it carries each millisecond, as far as the check counts them.
    Counted(Count),
    /// Calls that grow without bound.
    Grows(Growth),
}

/// The items a flow carries each millisecond, as far as the check counts them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Count {
    /// The items it counts.
    counted: Rational,
    /// Whether a number the cost check bounds, on the flow or upstream,
    /// that no `load.fan_out` counts comes on top of them.
    uncounted: bool,
}

impl Count {
    /// `counted` items, with none on top.
    const fn of(counted: Rational) -> Count {
        Count {
            counted,
            uncounted: false,
        }
    }

    /// A bounded number of items no `load.fan_out` counts.
    fn uncounted() -> Count {
        Count {
            counted: Rational::from(0),
            uncounted: true,
        }
    }

    /// It times `by`, none where that passes the numbers the check computes.
    fn times(self, by: Rational) -> Option<Count> {
        let none = Rational::from(0);
        Some(Count {
            counted: self.counted.checked_mul(by).ok()?,
            uncounted: self.uncounted && by != none,
        })
    }

    /// It and `other`, none where that passes the numbers the check computes.
    fn plus(self, other: Count) -> Option<Count> {
        Some(Count {
            counted: self.counted.checked_add(other.counted).ok()?,
            uncounted: self.uncounted || other.uncounted,
        })
    }
}

/// Why a flow's calls grow without bound.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Growth {
    /// The chain of rates, copies, tries and calls that makes them grow.
    chain: CitedText<Cited>,
    /// The quotas its own calls that grow draw on, none where it carries
    /// on the growth of a flow upstream.
    quotas: Vec<Quota>,
    /// Whether its own calls grow, rather than a flow's upstream.
    own: bool,
}

/// The calls the functions that the ops arriving at a flow's sender run
/// make over the flow, as the cost check weighs them.
#[derive(Default)]
struct Fan {
    /// Why its calls grow, for each op whose function makes calls over it
    /// that grow with a factor.
    grows: Vec<CitedText<Cited>>,
    /// Whether such a function makes calls over it that a constant bounds.
    bounded: bool,
    /// The quotas the calls that grow draw on.
    quotas: Vec<Quota>,
}

/// The rates of the design's flows, computed from the flows to each sender.
struct Rates<'m> {
    cx: &'m Cx<'m>,
    eval: Eval<'m>,
    handlers: &'m Handlers,
    /// Each flow's rate once computed, by its line's node: a rate is asked
    /// once per path through the flows, and the read by key makes it one
    /// computation per check.
    rated: BTreeMap<NodeRef, Result<Rate, Gap>>,
    /// The flows whose rate is being computed, by their line's node: the
    /// read by key that finds a rate resting on itself, a `Why::Cycle`.
    computing: Vec<NodeRef>,
}

impl<'m> Rates<'m> {
    /// The number `attr` gives `field`, or why it gives none.
    fn given(
        &mut self,
        attr: AttrRef<'m>,
        field: Declared<'m, kind::Field>,
    ) -> Result<Rational, CitedText<Cited>> {
        match self.eval.given(attr, field) {
            Ok(value) => value
                .raw()
                .as_num()
                .ok_or_else(|| CitedText::new().text("it is no number")),
            Err(why) => Err(why.said()),
        }
    }

    /// The number `attr` gives `field`, or the gap on `line` where it gives none.
    fn number(
        &mut self,
        line: LineRef<'m>,
        attr: AttrRef<'m>,
        field: Declared<'m, kind::Field>,
    ) -> Result<Rational, Gap> {
        self.given(attr, field).map_err(|said| {
            let attr = attr.record().path();
            Gap::of(line, Why::Value { attr, said })
        })
    }

    /// The copies and the tries of each call over `line`.
    fn copies_tries(&mut self, line: LineRef<'m>) -> Result<(Rational, Rational), Gap> {
        let cx = self.cx;
        let roles = cx.roles();
        let model = cx.model();
        let copies = match model.nearest(line.at(), roles.hedged) {
            Some(attr) => self.number(line, attr, roles.hedged_copies)?,
            None => Rational::from(1),
        };
        let retries = match model.nearest(line.at(), roles.retries) {
            Some(attr) => self.number(line, attr, roles.retries_most)?,
            None => Rational::from(0),
        };
        let tries = retries
            .checked_add(Rational::from(1))
            .map_err(|_| Gap::of(line, Why::Overflow))?;
        Ok((copies, tries))
    }

    /// The copies and tries of each call over `line` in words, where the
    /// check computes them.
    fn copies_tries_said(&mut self, line: LineRef<'m>) -> CitedText<Cited> {
        match self.copies_tries(line) {
            Ok((copies, tries)) => {
                CitedText::new().text(&format!(" × {copies} copies × {tries} tries"))
            }
            Err(_) => CitedText::new(),
        }
    }

    /// The items `line` carries each millisecond: its `load.rate`, or the
    /// items that arrive at its sender times its fan-out, which the calls
    /// of its sender's ops give where they grow and its `load.fan_out`
    /// states otherwise.
    fn rate(&mut self, line: LineRef<'m>) -> Result<Rate, Gap> {
        let at = line.at();
        if let Some(rate) = self.rated.get(&at) {
            return rate.clone();
        }
        if self.computing.contains(&at) {
            return Err(Gap::of(line, Why::Cycle));
        }
        self.computing.push(at);
        let rate = self.rate_of(line);
        self.computing.pop();
        self.rated.insert(at, rate.clone());
        rate
    }

    /// The rate of `line`, with it among those being computed.
    fn rate_of(&mut self, line: LineRef<'m>) -> Result<Rate, Gap> {
        let cx = self.cx;
        let roles = cx.roles();
        if let Some(attr) = cx.model().nearest(line.at(), roles.rate) {
            let most = self.number(line, attr, roles.rate_most)?;
            let per = self.number(line, attr, roles.rate_per)?;
            let rate = most.checked_div(per).map_err(|_| {
                let said = CitedText::new().text("its most over its per is no number");
                let attr = attr.record().path();
                Gap::of(line, Why::Value { attr, said })
            })?;
            return Ok(Rate::Counted(Count::of(rate)));
        }
        let fan = self.fan(line);
        if !fan.grows.is_empty() {
            let mut chain = CitedText::new();
            for (at, why) in fan.grows.iter().enumerate() {
                chain = if at == 0 { chain } else { chain.text(". ") }.then(why);
            }
            let quotas = fan.quotas;
            return Ok(Rate::Grows(Growth {
                chain,
                quotas,
                own: true,
            }));
        }
        let stated = cx.model().nearest(line.at(), roles.fan_out);
        let feeds = line.feeds();
        if feeds.is_empty() || (stated.is_none() && !fan.bounded) {
            return Err(Gap::of(line, Why::Rate));
        }
        let Some(stated) = stated else {
            // Calls a constant bounds carry on growth upstream, and are otherwise a number not counted.
            return Ok(match self.arrivals(&feeds) {
                Ok(Rate::Grows(upstream)) => {
                    Rate::Grows(self.carried(line, upstream, "a bounded number of"))
                }
                Ok(Rate::Counted(_)) | Err(_) => Rate::Counted(Count::uncounted()),
            });
        };
        let calls = self.number(line, stated, roles.fan_out_calls)?;
        Ok(match self.arrivals(&feeds)? {
            Rate::Counted(arrivals) => Rate::Counted(
                arrivals
                    .times(calls)
                    .ok_or_else(|| Gap::of(line, Why::Overflow))?,
            ),
            Rate::Grows(upstream) => Rate::Grows(self.carried(line, upstream, &calls.to_string())),
        })
    }

    /// The growth of `upstream` carried on over `line`, whose sender makes
    /// `calls` calls over it for each that arrives.
    fn carried(&mut self, line: LineRef<'m>, upstream: Growth, calls: &str) -> Growth {
        let then = CitedText::<Cited>::new()
            .text(&format!(", then × {calls} calls each over the flow from "))
            .cite(line.from().path())
            .text(" to ")
            .cite(line.to().path());
        let chain = upstream
            .chain
            .then(&then)
            .then(&self.copies_tries_said(line));
        Growth {
            chain,
            quotas: Vec::new(),
            own: false,
        }
    }

    /// The calls that arrive over `feeds` each millisecond: rate × copies ×
    /// tries, or the first feed's whose calls grow without bound, which
    /// stands whatever the other feeds compute.
    fn arrivals(&mut self, feeds: &[LineRef<'m>]) -> Result<Rate, Gap> {
        let mut sum = Ok(Rate::Counted(Count::of(Rational::from(0))));
        for &line in feeds {
            let calls = self.rate(line).and_then(|rate| match rate {
                Rate::Counted(rate) => {
                    let (copies, tries) = self.copies_tries(line)?;
                    let calls = (rate.times(copies)).and_then(|calls| calls.times(tries));
                    calls
                        .map(Rate::Counted)
                        .ok_or_else(|| Gap::of(line, Why::Overflow))
                }
                Rate::Grows(growth) => Ok(Rate::Grows(growth)),
            });
            sum = match (sum, calls) {
                (Ok(Rate::Grows(chain)), _) | (_, Ok(Rate::Grows(chain))) => Ok(Rate::Grows(chain)),
                (Err(gap), _) | (_, Err(gap)) => Err(gap),
                (Ok(Rate::Counted(held)), Ok(Rate::Counted(calls))) => (held.plus(calls))
                    .map(Rate::Counted)
                    .ok_or_else(|| Gap::of(line, Why::Overflow)),
            };
        }
        sum
    }

    /// The calls the functions that the ops arriving at `line`'s sender
    /// run make over it: to its receiver, or to an op it carries.
    fn fan(&mut self, line: LineRef<'m>) -> Fan {
        let to = line.to().sym();
        let carried: Vec<Sym> = line.ops().map(|op| op.sym()).collect();
        let over = |site: &&Site| site.to == to || carried.contains(&site.to);
        let mut fan = Fan::default();
        let handlers = self.handlers;
        let tries = self.copies_tries_said(line).text(" over the flow");
        for feed in line.feeds() {
            for op in feed.ops() {
                let Some(handler) = handlers.of(op.sym()) else {
                    continue;
                };
                let sites: Vec<&Site> = handler.sites.iter().filter(over).collect();
                let grows: Vec<&Site> = (sites.iter().copied()).filter(|site| site.grows).collect();
                fan.bounded |= sites.len() > grows.len();
                if grows.is_empty() {
                    continue;
                }
                for quota in grows.iter().filter_map(|site| site.quota.as_ref()) {
                    if !fan.quotas.contains(quota) {
                        fan.quotas.push(quota.clone());
                    }
                }
                let why = self.why_grows((feed, op), handler, (&grows, &tries));
                fan.grows.push(why);
            }
        }
        fan
    }

    /// Why the calls `op`, arriving over `feed`, makes grow: what arrives
    /// times each of the calls `grows` that its function makes times the
    /// copies and tries over the flow, said as `over`, and the copies that
    /// pile up where those calls go on after its caller stops waiting.
    fn why_grows(
        &mut self,
        (feed, op): (LineRef<'m>, Declared<'m, kind::Op>),
        handler: &Handler,
        (grows, over): (&[&Site], &CitedText<Cited>),
    ) -> CitedText<Cited> {
        let mut said = CitedText::new()
            .cite(op.path())
            .text(" from ")
            .cite(feed.from().path());
        if let Ok(Rate::Counted(Count {
            counted: rate,
            uncounted: false,
        })) = self.rate(feed)
        {
            let per_second = rate.checked_mul(Rational::from(1000)).ok();
            if let Some(per_second) = per_second {
                said = said.text(&format!(" at {per_second}/s"));
            }
        }
        said = said.then(&self.copies_tries_said(feed)).text(" × ");
        for (at, site) in grows.iter().enumerate() {
            said = if at == 0 { said } else { said.text(" + ") }.then(&site.calls);
        }
        said = said.then(over);
        match &handler.outlives {
            Some(limit) => said
                .text(", and its function does not stop them when its caller stops waiting, so each reload or retry after its clock.limit of ")
                .then(limit)
                .text(" adds a whole copy"),
            None => said,
        }
    }

    /// What `line` brings its receiver to hold at once, or none where it
    /// carries no waited op or its calls grow without bound.
    fn term(&mut self, line: LineRef<'m>) -> Result<Option<Term>, Gap> {
        let ops: Vec<_> = line
            .ops()
            .filter(|op| op.waits().waiting().is_some())
            .collect();
        if ops.is_empty() {
            return Ok(None);
        }
        let mut hold = Rational::from(0);
        for op in &ops {
            let limit = self
                .eval
                .limit(*op, Some(line))
                .map_err(|why| {
                    let (op, said) = (op.path(), why.said());
                    Gap::of(line, Why::Limit { op, said })
                })?
                .ok_or_else(|| Gap::of(line, Why::Hold { op: op.path() }))?;
            hold = hold.max(limit);
        }
        // Calls that grow are reported on their flow.
        let Rate::Counted(Count {
            counted: rate,
            uncounted,
        }) = self.rate(line)?
        else {
            return Ok(None);
        };
        let (copies, tries) = self.copies_tries(line)?;
        let thousand = Rational::from(1000);
        let overflow = || Gap::of(line, Why::Overflow);
        let per_second = rate.checked_mul(thousand).map_err(|_| overflow())?;
        let seconds = hold.checked_div(thousand).map_err(|_| overflow())?;
        let load = (per_second.checked_mul(copies))
            .and_then(|load| load.checked_mul(tries))
            .and_then(|load| load.checked_mul(seconds))
            .map_err(|_| overflow())?;
        Ok(Some(Term {
            from: line.from().path(),
            ops: ops.iter().map(Declared::path).collect(),
            rate: per_second,
            copies,
            tries,
            hold: seconds,
            load,
            uncounted,
        }))
    }

    /// Whether the calls over `line` grow without bound.
    fn grows(&mut self, line: LineRef<'m>) -> bool {
        matches!(self.rate(line), Ok(Rate::Grows(_)))
    }

    /// What a bounded number of calls upstream of `line` exhausts where its
    /// calls grow without bound as `growth` says: the capacity of its
    /// receiver and of its sender, which holds each call it makes while it
    /// waits for the answer, and each quota the calls draw on.
    fn exhausts(&mut self, line: LineRef<'m>, growth: &Growth) -> Vec<Exhausted> {
        let roles = self.cx.roles();
        let mut exhausts = Vec::new();
        for component in [line.to(), line.from()] {
            let capacity = component
                .at()
                .and_then(|at| self.cx.model().nearest(at, roles.capacity));
            if let Some(capacity) = capacity {
                let most = self.given(capacity, roles.capacity_most).ok();
                let component = component.path();
                exhausts.push(Exhausted::Capacity { component, most });
            }
        }
        exhausts.extend(growth.quotas.iter().cloned().map(Exhausted::Quota));
        exhausts
    }
}

/// Each flow whose calls grow without bound from or to a component `via
/// load.capacity` or on a quota, and each whose `load.fan_out` states a
/// bound on such calls; then each component `via load.capacity` that no
/// such flow reaches whose flows bring more calls to hold at once than its
/// capacity, each flow to one whose load is not known, and each one whose
/// capacity or sum of terms is not a number the check computes.
pub(crate) fn check<'m>(cx: &'m Cx<'m>, handlers: &'m Handlers, out: &mut Report<'_, '_>) {
    let roles = cx.roles();
    let mut rates = Rates {
        cx,
        eval: Eval::over(cx.within()),
        handlers,
        rated: BTreeMap::new(),
        computing: Vec::new(),
    };
    for line in cx.model().lines() {
        let Ok(Rate::Grows(growth)) = rates.rate(line) else {
            continue;
        };
        let place = (line.at(), Subject::declared(line.from()));
        let (from, to) = (line.from().path(), line.to().path());
        if growth.own && cx.model().nearest(line.at(), roles.fan_out).is_some() {
            let conflict = Load::Conflict {
                from: from.clone(),
                to: to.clone(),
            };
            out.say(place.clone(), &conflict);
        }
        let exhausts = rates.exhausts(line, &growth);
        if !exhausts.is_empty() {
            let chain = growth.chain;
            out.say(
                place,
                &Load::Unbounded {
                    from,
                    to,
                    exhausts,
                    chain,
                },
            );
        }
    }
    for component in cx.declared::<kind::Component>() {
        let Some(node) = component.at() else {
            continue;
        };
        let Some(capacity) = cx.model().nearest(node, roles.capacity) else {
            continue;
        };
        // Calls that grow exhaust it whatever its number, as their flow's finding says.
        let mut reached =
            (cx.model().lines()).filter(|line| line.to() == component || line.from() == component);
        if reached.any(|line| rates.grows(line)) {
            continue;
        }
        let place = (capacity.at(), Subject::declared(component));
        let most = match rates.given(capacity, roles.capacity_most) {
            Ok(most) => most,
            Err(said) => {
                let component = component.path();
                out.say(place, &Load::NoCapacity { component, said });
                continue;
            }
        };
        let mut terms = Vec::new();
        for line in component.flows_in() {
            match rates.term(line) {
                Ok(Some(term)) => terms.push(term),
                Ok(None) => {}
                Err(gap) => out.say(
                    place.clone(),
                    &Load::Unknown {
                        component: component.path(),
                        gap,
                    },
                ),
            }
        }
        let total = terms
            .iter()
            .try_fold(Rational::from(0), |sum, term| sum.checked_add(term.load));
        let Ok(total) = total else {
            out.say(
                place,
                &Load::NoSum {
                    component: component.path(),
                },
            );
            continue;
        };
        if total > most {
            out.say(
                place,
                &Load::Over {
                    component: component.path(),
                    capacity: most,
                    total,
                    terms,
                },
            );
        }
    }
}
