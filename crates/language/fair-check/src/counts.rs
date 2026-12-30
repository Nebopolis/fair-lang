//! The numbers that `via ends_by` states, each asked at the calls between functions that are
//! not seen to end without one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fair_base::{Cited, CitedText};
use fair_names::symbols::{Callable, Group as _, Routine};
use fair_sema::model::Modelled;
use fair_sema::model::count::{Count, Unended};
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::lines::AttrRef;
use fair_syntax::NodeRef;

use crate::attrs::{Fault, Miscounted};
use crate::check::Report;
use crate::ends::{self, Call, Held};
use crate::oblige::{Asked, Falls};
use crate::routines::{Leads, Owed};
use crate::within::Subject;

/// Each routine with its declaration.
pub(crate) type Decls<'m> = BTreeMap<Routine, Declared<'m, kind::RoutineDecl>>;

/// The counts stated on a function, or those it takes over.
type Counts<'m> = Vec<Count<'m>>;

/// A count that both functions of a call have.
#[derive(Clone, Debug)]
enum Number<'m> {
    /// The call hands on what it reads as it is.
    Kept(Count<'m>),
    /// It is asked whether the call makes it less, and whether it makes it no greater.
    Asked([Falls<'m>; 2]),
}

/// A call between two functions that call each other.
#[derive(Clone, Debug)]
struct Back<'m> {
    at: NodeRef,
    of: CitedText<Cited>,
    callee: CitedText<Cited>,
    /// What it hands on of the parameters.
    call: Call<Routine>,
    /// None where only the function that makes it has a count.
    numbers: Option<Vec<Number<'m>>>,
}

/// The calls between functions that call each other, which end only where goals show it.
#[derive(Clone, Debug)]
pub(crate) struct Waiting<'m>(Vec<Back<'m>>);

impl<'m> Waiting<'m> {
    /// The goals it waits for.
    pub(crate) fn goals(&self) -> impl Iterator<Item = &Falls<'m>> {
        let numbers = self.0.iter().flat_map(|back| back.numbers.iter().flatten());
        numbers.flat_map(|number| match number {
            Number::Kept(_) => &[][..],
            Number::Asked(goals) => goals,
        })
    }

    /// How many goals all of `waiting` wait for.
    pub(crate) fn waited_for(waiting: &[Waiting<'_>]) -> usize {
        waiting.iter().map(|calls| calls.goals().count()).sum()
    }

    /// Says which of them to blame where they need not end, and gives whether they do. Of
    /// each count asked about, `handed` gives what the call hands on, and that in words
    /// where it is known.
    pub(crate) fn say_unended(
        &self,
        out: &mut Report<'_, '_>,
        mut handed: impl FnMut(&Falls<'m>) -> (Option<Held>, Option<CitedText<Cited>>),
    ) -> bool {
        let places = self.0.iter().flat_map(|back| back.call.hands_on.keys());
        // Each count is one more parameter, after those of every function.
        let past = (places.map(|(from, to)| from.max(to) + 1).max()).unwrap_or_default();
        let (mut calls, mut told) = (Vec::new(), Vec::new());
        for back in &self.0 {
            let (of, callee) = (back.of.clone(), back.callee.clone());
            let mut call = back.call.clone();
            let mut counts = Vec::new();
            // A call that no count is of is to blame only beside others like it.
            let has_none = back.numbers.as_ref().is_some_and(Vec::is_empty);
            let mut most = has_none.then_some(Held::Less);
            for number in back.numbers.iter().flatten() {
                let (count, (held, said)) = match number {
                    Number::Kept(count) => {
                        let said = count.said().text(" stays as it is");
                        (count, (Some(Held::Same), Some(said)))
                    }
                    Number::Asked([less, _]) => (&less.asked.to, handed(less)),
                };
                let at = past + count.place;
                call.hands_on.extend(held.map(|held| ((at, at), held)));
                most = most.max(held);
                counts.extend(said);
            }
            calls.push(call);
            let owed = match back.numbers {
                None => Owed::Uncounted { of, callee },
                Some(_) if counts.is_empty() => Owed::Recursion { of },
                Some(_) => Owed::Unended { of, callee, counts },
            };
            told.push((most, back.at, owed));
        }
        let endless = ends::endless(&calls);
        // Those that hand on the least of a count are to blame.
        let least = endless.iter().map(|at| told[*at].0).min();
        for (most, at, owed) in endless.iter().map(|at| &told[*at]) {
            if Some(*most) == least {
                out.say((*at, Subject::WHOLE), owed);
            }
        }
        !endless.is_empty()
    }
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
        let counts = own.map(|(of, counts)| (*of, counts.clone())).collect();
        let mut circle = Circle { functions, counts };
        while let Some((to, count)) = circle.next_taken_over(stated, leads) {
            circle.counts.entry(to).or_default().push(count);
        }
        circle
    }

    /// A count that a function which states none takes over from a call and has not yet.
    fn next_taken_over(
        &self,
        stated: &BTreeMap<Routine, Counts<'m>>,
        leads: &[Leads<'m>],
    ) -> Option<(Routine, Count<'m>)> {
        let open = (leads.iter()).filter(|one| self.holds(one) && !stated.contains_key(&one.to));
        open.flat_map(|one| {
            let from = self.counts.get(&one.from).into_iter().flatten();
            from.map(move |count| (one, count))
        })
        .find_map(|(one, count)| {
            let has = self.at(one.to, count.place).is_some();
            let taken = (!has).then(|| count.taken_over(&one.call)).flatten()?;
            Some((one.to, taken))
        })
    }

    /// The count of `of` at `place`.
    fn at(&self, of: Routine, place: usize) -> Option<&Count<'m>> {
        let mut counts = self.counts.get(&of)?.iter();
        counts.find(|count| count.place == place)
    }

    /// Whether `call` is between two of its functions.
    fn holds(&self, call: &Leads<'m>) -> bool {
        self.functions.contains(&call.from) && self.functions.contains(&call.to)
    }

    /// What `call`, which `by` makes, does to each count of both its functions, asked with
    /// nothing given that rests on one of `unended`: none where only `by` has one.
    fn numbers(
        &self,
        call: &Leads<'m>,
        by: Option<Declared<'m, kind::CallableDecl>>,
        unended: &Arc<Unended>,
    ) -> Option<Vec<Number<'m>>> {
        let Some(from) = self.counts.get(&call.from) else {
            return Some(Vec::new());
        };
        self.counts.get(&call.to)?;
        let number = |before: &Count<'m>| {
            let after = self.at(call.to, before.place)?;
            if (before.taken_over(&call.call)).is_some_and(|taken| taken.is(after)) {
                return Some(Number::Kept(after.clone()));
            }
            let asked = Arc::new(by?.counted(call.call.call, (before, after))?);
            Some(Number::Asked([true, false].map(|strictly| Falls {
                asked: Arc::clone(&asked),
                unended: Arc::clone(unended),
                strictly,
            })))
        };
        Some(from.iter().filter_map(number).collect())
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
        for (mark, count) in marks {
            let why = match (circle, count) {
                (None, _) => Some(Miscounted::Unneeded),
                // Its error is shown as itself.
                (Some(_), None) => None,
                (Some(circle), Some(count)) if calls_one(&count, circle) => {
                    Some(Miscounted::OfItself)
                }
                (Some(_), Some(count)) if count.of.sound().is_none() => Some(Miscounted::OfSteps),
                (Some(_), Some(count)) => {
                    own.push(count);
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

/// Says which of `calls`, each with what it is seen to hand on, need not end, and asks what
/// they do to the counts where that tells.
pub(crate) fn check<'m>(
    model: &Modelled,
    decls: &Decls<'m>,
    calls: Vec<(Leads<'m>, Call<Routine>)>,
    (out, asked): (&mut Report<'_, '_>, &mut Asked<'_, 'm>),
) {
    let callable = |of: &Routine| decls.get(of)?.as_kind::<kind::CallableDecl>();
    let marks = (decls.keys()).filter_map(|of| Some((*of, callable(of)?.ends_by())));
    let marks = marks.filter(|(_, marks)| !marks.is_empty()).collect();
    let (leads, calls): (Vec<_>, Vec<_>) = calls.into_iter().unzip();
    let endless = ends::endless(&calls).into_iter();
    let circles = endless.map(|at| ends::circle_of(&calls, calls[at].from));
    let circles: BTreeSet<_> = circles.collect();
    let (stated, misstated) = stated(marks, decls, &circles, out);
    // A count with an error of its own is said by that alone.
    for functions in (circles.into_iter()).filter(|circle| circle.is_disjoint(&misstated)) {
        let symbols = functions.iter().map(|of| of.symbol()).collect();
        let unended = Arc::new(model.unended(symbols));
        let circle = Circle::of(functions, &stated, &leads);
        let own = (leads.iter().zip(&calls)).filter(|(one, _)| circle.holds(one));
        let backs = own.map(|(one, call)| Back {
            at: one.call.call.term.at(),
            of: decls[&one.from].said(),
            callee: decls[&one.to].said(),
            call: call.clone(),
            numbers: circle.numbers(one, callable(&one.from), &unended),
        });
        let waiting = Waiting(backs.collect());
        // Where they need not end whatever the goals say, none is asked.
        if !waiting.say_unended(out, |_| (Some(Held::Less), None)) {
            asked.wait(waiting);
        }
    }
}
