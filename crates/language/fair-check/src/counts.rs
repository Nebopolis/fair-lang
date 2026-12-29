//! The numbers that `via ends_by` states, each asked at the calls between functions that are
//! not seen to end without one.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use fair_base::{Cited, CitedText};
use fair_names::symbols::{Callable, Group as _, Routine};
use fair_prove::{Falls, Prover};
use fair_sema::model::count::Count;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::lines::AttrRef;

use crate::attrs::{Fault, Miscounted};
use crate::check::Report;
use crate::ends::{self, Call, Held};
use crate::layer::Cx;
use crate::routines::{Leads, Owed};
use crate::within::Subject;

/// Each routine with its declaration.
pub(crate) type Decls<'m> = BTreeMap<Routine, Declared<'m, kind::RoutineDecl>>;

/// The counts of a function, each by its place among those stated on it or on the one it
/// takes them over from.
type Counts<'m> = BTreeMap<usize, Count<'m>>;

/// What was asked of a call.
#[derive(Default)]
pub(crate) struct Told {
    /// The most it is shown to hand on of a count.
    pub(crate) held: Option<Held>,
    /// What is said of it where its circle need not end: none where a count of the circle
    /// has an error of its own.
    pub(crate) owed: Option<Owed>,
}

/// Functions that call each other, with the counts of each.
struct Circle<'m> {
    functions: BTreeSet<Routine>,
    counts: BTreeMap<Routine, Counts<'m>>,
}

impl<'m> Circle<'m> {
    /// The circle `functions` with the counts that `stated` gives, handed on to each
    /// function that states none.
    fn of(
        functions: BTreeSet<Routine>,
        stated: &BTreeMap<Routine, Counts<'m>>,
        leads: &[Leads<'m>],
    ) -> Circle<'m> {
        let own = functions.iter().filter_map(|of| stated.get_key_value(of));
        let own = own.filter(|(_, counts)| !counts.is_empty());
        let counts = own.map(|(of, counts)| (*of, counts.clone())).collect();
        let mut circle = Circle { functions, counts };
        while let Some((to, place, count)) = circle.next_taken_over(stated, leads) {
            circle.counts.entry(to).or_default().insert(place, count);
        }
        circle
    }

    /// A count that a function which states none takes over from a call and has not yet.
    fn next_taken_over(
        &self,
        stated: &BTreeMap<Routine, Counts<'m>>,
        leads: &[Leads<'m>],
    ) -> Option<(Routine, usize, Count<'m>)> {
        let open = (leads.iter()).filter(|one| self.holds(one) && !stated.contains_key(&one.to));
        open.flat_map(|one| {
            let from = self.counts.get(&one.from).into_iter().flatten();
            from.map(move |(place, count)| (one, *place, count))
        })
        .find_map(|(one, place, count)| {
            let has = (self.counts.get(&one.to)).is_some_and(|counts| counts.contains_key(&place));
            let taken = (!has).then(|| count.taken_over(&one.call)).flatten()?;
            Some((one.to, place, taken))
        })
    }

    /// Whether `call` is between two of its functions.
    fn holds(&self, call: &Leads<'m>) -> bool {
        self.functions.contains(&call.from) && self.functions.contains(&call.to)
    }
}

/// Whether `count` calls one of `functions`.
fn calls_one(count: &Count<'_>, functions: &BTreeSet<Routine>) -> bool {
    let callable = functions.iter().filter_map(|of| Callable::of(of.symbol()));
    callable.into_iter().any(|of| count.calls(of))
}

/// The counts that show that a circle of `circles` ends, and the functions with another
/// `via ends_by`, each said.
fn stated<'m>(
    marks: BTreeMap<Routine, Vec<(AttrRef<'m>, Option<Count<'m>>)>>,
    decls: &Decls<'m>,
    circles: &BTreeSet<BTreeSet<Routine>>,
    out: &mut Report<'_, '_>,
) -> (BTreeMap<Routine, Counts<'m>>, BTreeSet<Routine>) {
    let mut stated = BTreeMap::new();
    let mut misstated = BTreeSet::new();
    for (function, marks) in marks {
        let circle = circles.iter().find(|circle| circle.contains(&function));
        let own: &mut Counts<'m> = stated.entry(function).or_default();
        for (place, (mark, count)) in marks.into_iter().enumerate() {
            let why = match (circle, count) {
                (None, _) => Some(Miscounted::Unneeded),
                // Its error is shown as itself.
                (Some(_), None) => None,
                (Some(circle), Some(count)) if calls_one(&count, circle) => {
                    Some(Miscounted::OfItself)
                }
                (Some(_), Some(count)) if count.of.sound().is_none() => Some(Miscounted::OfSteps),
                (Some(_), Some(count)) => {
                    own.insert(place, count);
                    continue;
                }
            };
            misstated.insert(function);
            if let Some(why) = why {
                let of = decls[&function].said();
                out.say((mark.at(), Subject::WHOLE), &Fault::NoCount { of, why });
            }
        }
    }
    (stated, misstated)
}

/// Adds to each of `calls`, whose calls are those of `leads`, what it hands on of each
/// count of the functions that are not seen to end without one. What was asked of each call,
/// by its place.
pub(crate) fn ask<'m>(
    cx: &Cx<'m>,
    decls: &Decls<'m>,
    leads: &[Leads<'m>],
    calls: &mut [Call<Routine>],
    out: &mut Report<'_, '_>,
) -> BTreeMap<usize, Told> {
    let callable = |of: &Routine| decls.get(of)?.as_kind::<kind::CallableDecl>();
    let marks = (decls.keys()).filter_map(|of| Some((*of, callable(of)?.ends_by())));
    let marks: BTreeMap<_, _> = marks.filter(|(_, marks)| !marks.is_empty()).collect();
    let mut told = BTreeMap::new();
    if marks.is_empty() {
        return told;
    }
    let endless = ends::endless(calls).into_iter();
    let circles = endless.map(|at| ends::circle_of(calls, calls[at].from));
    let circles: BTreeSet<_> = circles.collect();
    let (stated, misstated) = stated(marks, decls, &circles, out);
    let places = calls.iter().flat_map(|call| call.hands_on.keys());
    // Each count is one more parameter, after those of every function.
    let past = (places.map(|(from, to)| from.max(to) + 1).max()).unwrap_or_default();
    let prover = Prover::over(cx.within());
    for functions in circles {
        let circle = Circle::of(functions, &stated, leads);
        let own = (leads.iter().enumerate()).filter(|(_, one)| circle.holds(one));
        if !circle.functions.is_disjoint(&misstated) {
            told.extend(own.map(|(at, _)| (at, Told::default())));
            continue;
        }
        if circle.counts.is_empty() {
            continue;
        }
        let functions = circle.functions.iter().map(|of| of.symbol()).collect();
        let unended = Rc::new(cx.model().unended(functions));
        for (at, one) in own {
            let (Some(by), Some(from)) = (callable(&one.from), circle.counts.get(&one.from)) else {
                continue;
            };
            let (of, callee) = (decls[&one.from].said(), decls[&one.to].said());
            let Some(to) = circle.counts.get(&one.to) else {
                if !stated.contains_key(&one.to) {
                    let owed = Some(Owed::Uncounted { of, callee });
                    told.insert(at, Told { held: None, owed });
                }
                continue;
            };
            let mut held = None;
            let mut counts = Vec::new();
            for (place, before, after) in
                (from.iter()).filter_map(|(place, before)| Some((*place, before, to.get(place)?)))
            {
                let of_count = (past + place, past + place);
                let taken = before.taken_over(&one.call);
                let falls = if taken.is_some_and(|taken| taken.is(after)) {
                    None
                } else if let Some(asked) = by.counted(one.call.call, (before, after)) {
                    Some(prover.falls(&asked, &unended))
                } else {
                    continue;
                };
                let how = match falls {
                    Some(Falls::Less) => Some(Held::Less),
                    Some(Falls::Same(_)) | None => Some(Held::Same),
                    Some(Falls::Unshown(_)) => None,
                };
                calls[at].hands_on.extend(how.map(|held| (of_count, held)));
                held = held.max(how);
                counts.push(said(place, (before, after), falls));
            }
            if !counts.is_empty() {
                let owed = Some(Owed::Unended { of, callee, counts });
                told.insert(at, Told { held, owed });
            }
        }
    }
    told
}

/// What a call does to the count at `place`, `before` of the function that makes it and
/// `after` of the one it calls: none where it hands on what the count reads as it is.
fn said(
    place: usize,
    (before, after): (&Count<'_>, &Count<'_>),
    falls: Option<Falls>,
) -> CitedText<Cited> {
    let of_many = |count: &Count<'_>| count.of.attrs().filter(AttrRef::states_a_count).count() > 1;
    let mut said = CitedText::new().text("the number that `via ends_by` on ");
    said = said.then(&after.of.said()).text(" states");
    if of_many(after) {
        said = said.text(&format!(" as number {}", place + 1));
    }
    let mut than = CitedText::<Cited>::new();
    if before.of != after.of {
        than = than.text(" than that of ").then(&before.of.said());
    }
    let (said, than, at) = match falls {
        None => return said.text(" stays as it is"),
        Some(Falls::Less) => return said.text(" gets less").then(&than),
        Some(Falls::Same(at)) => {
            let said = said.text(" gets no greater").then(&than);
            (said.text(", but"), CitedText::new(), at)
        }
        Some(Falls::Unshown(at)) => (said, than, at),
    };
    let and_stays = than.text(" and stay at or above zero");
    match at {
        Some(at) => (said.text(" does not get less").then(&and_stays))
            .text(" with ")
            .then(&at),
        None => (said.text(" is not shown to get less").then(&and_stays))
            .text(" (`via holds_by` names rules that show it)"),
    }
}
