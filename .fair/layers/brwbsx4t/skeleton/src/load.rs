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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// A bounded number of items no `load.fan_out` counts.
    fn uncounted() -> Count {
        todo!()
    }

    /// It times `by`, none where that passes the numbers the check computes.
    fn times(self, by: Rational) -> Option<Count> {
        todo!()
    }

    /// It and `other`, none where that passes the numbers the check computes.
    fn plus(self, other: Count) -> Option<Count> {
        todo!()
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
    /// The quotas the calls that grow draw on.
    quotas: Vec<Quota>,
}

/// How many calls a flow makes for each that arrives at its sender.
#[derive(Clone, Copy)]
enum Carries {
    /// As many as its `load.fan_out` states.
    Stated(Rational),
    /// A number the cost check bounds and no `load.fan_out` counts.
    Bounded,
}

impl Carries {
    /// The number in words.
    fn said(self) -> String {
        todo!()
    }
}

/// The calls the function of an op that arrives over a flow makes over
/// another.
type MadeOver<'m> = (
    LineRef<'m>,
    Declared<'m, kind::Op>,
    &'m Handler,
    Vec<&'m Site>,
);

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
        todo!()
    }

    /// The number `attr` gives `field`, or the gap on `line` where it gives none.
    fn number(
        &mut self,
        line: LineRef<'m>,
        attr: AttrRef<'m>,
        field: Declared<'m, kind::Field>,
    ) -> Result<Rational, Gap> {
        todo!()
    }

    /// The copies and the tries of each call over `line`.
    fn copies_tries(&mut self, line: LineRef<'m>) -> Result<(Rational, Rational), Gap> {
        todo!()
    }

    /// The copies and tries of each call over `line` in words, where the
    /// check computes them.
    fn copies_tries_said(&mut self, line: LineRef<'m>) -> CitedText<Cited> {
        todo!()
    }

    /// The items `line` carries each millisecond: its `load.rate`, or the
    /// items that arrive at its sender times its fan-out, which the calls
    /// of its sender's ops give where they grow and its `load.fan_out`
    /// states otherwise.
    fn rate(&mut self, line: LineRef<'m>) -> Result<Rate, Gap> {
        todo!()
    }

    /// The rate of `line`, with it among those being computed.
    fn rate_of(&mut self, line: LineRef<'m>) -> Result<Rate, Gap> {
        todo!()
    }

    /// How many calls `line` makes for each that arrives at its sender: none
    /// where it states its own rate, where nothing arrives, or where neither
    /// a `load.fan_out` nor the cost check says.
    fn carries_on(&mut self, line: LineRef<'m>) -> Result<Option<Carries>, Gap> {
        todo!()
    }

    /// Whether the calls of `line`'s own sender over it grow, where it states
    /// no rate.
    fn grows_itself(&self, line: LineRef<'m>) -> bool {
        todo!()
    }

    /// The nearest flow upstream of `line` whose own calls grow, with the
    /// flows that carry them on to the sender of `line`, in order. It reads
    /// the flows alone and no rate, so it is the same whichever rate is asked
    /// first.
    fn grower(&mut self, line: LineRef<'m>) -> Option<(LineRef<'m>, Vec<LineRef<'m>>)> {
        todo!()
    }

    /// The growth that reaches the sender of `line`, none where none does.
    fn growth_into(&mut self, line: LineRef<'m>) -> Result<Option<Growth>, Gap> {
        todo!()
    }

    /// The growth of `upstream` carried on over `line`, whose sender makes
    /// `calls` calls over it for each that arrives.
    fn carried(&mut self, line: LineRef<'m>, upstream: Growth, calls: &str) -> Growth {
        todo!()
    }

    /// The calls that arrive over `feeds`, none of which grow, each
    /// millisecond: rate × copies × tries.
    fn arrivals(&mut self, feeds: &[LineRef<'m>]) -> Result<Count, Gap> {
        todo!()
    }

    /// The calls the function of each op arriving at `line`'s sender makes
    /// over it: to its receiver, or to an op it carries.
    fn made_over(&self, line: LineRef<'m>) -> Vec<MadeOver<'m>> {
        todo!()
    }

    /// Why the calls of `line`'s own sender over it grow, where they do.
    fn fan(&mut self, line: LineRef<'m>) -> Fan {
        todo!()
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
        todo!()
    }

    /// What `line` brings its receiver to hold at once, or none where it
    /// carries no waited op or its calls grow without bound.
    fn term(&mut self, line: LineRef<'m>) -> Result<Option<Term>, Gap> {
        todo!()
    }

    /// Whether the calls over `line` grow without bound.
    fn grows(&mut self, line: LineRef<'m>) -> bool {
        todo!()
    }

    /// What a bounded number of calls upstream of `line` exhausts where its
    /// calls grow without bound as `growth` says: the capacity of its
    /// receiver and of its sender, which holds each call it makes while it
    /// waits for the answer, and each quota the calls draw on.
    fn exhausts(&mut self, line: LineRef<'m>, growth: &Growth) -> Vec<Exhausted> {
        todo!()
    }
}

/// Each flow whose calls grow without bound from or to a component `via
/// load.capacity` or on a quota, and each whose `load.fan_out` states a
/// bound on such calls; then each component `via load.capacity` that no
/// such flow reaches whose flows bring more calls to hold at once than its
/// capacity, each flow to one whose load is not known, and each one whose
/// capacity or sum of terms is not a number the check computes.
pub(crate) fn check<'m>(cx: &'m Cx<'m>, handlers: &'m Handlers, out: &mut Report<'_, '_>) {
    todo!()
}
