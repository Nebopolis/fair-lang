//! Whether a machine can go on to an end from each state it comes to, as its
//! tables and the guards of its cases say. Each event it takes may come. A
//! state has a way on where, whatever holds, some event takes a case that leads
//! to an end or to a state that has one. Of a machine with no end, a state has a
//! way on where it can be left for another.

use fair_sema::model::handles::{Branded, Own, Per, State, States, StepRef, Taker};

use super::{Guards, Level, Taken, Truths, from, leaves, reached};
use crate::lower::NoTerm;

/// Plain truths, where a const that chooses a state takes each state its
/// callback admits when the flag is true, or none when false.
struct Chosen<'a, F>(bool, &'a mut F);

impl<'m, 'b, F> Truths<'m, 'b> for Chosen<'_, F>
where
    F: FnMut(Own<'b, States<'m>>, Own<'b, State<'m>>) -> bool,
{
    type T = bool;

    fn truth(&mut self, holds: bool) -> bool {
        holds
    }

    fn any(&mut self, parts: &[bool]) -> bool {
        parts.contains(&true)
    }

    fn all(&mut self, parts: &[bool]) -> bool {
        !parts.contains(&false)
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<bool, NoTerm<'m>> {
        if !set.contains(*state) {
            return Ok(false);
        }
        if !set.chooses() {
            return Ok(true);
        }
        Ok(self.0 && (self.1)(set, state))
    }
}

/// Which states of a machine are among some.
type Among<'m, 'b> = Per<'m, 'b, State<'m>, bool>;

/// What the tables say of the ways on of a machine.
pub(crate) enum WaysOn<'m> {
    /// Each state it may come to has one, or is left by no case at all.
    Each,
    /// This one, which it comes to, has none.
    NoneFrom(State<'m>),
    /// So has each but these, which it may come to and of which the tables do
    /// not tell.
    Untold(Vec<State<'m>>),
}

/// Adds to `known` each state of `m` that `joins` it, by those in it so far.
fn close<'m, 'b>(
    m: Branded<'m, 'b>,
    known: &mut Among<'m, 'b>,
    mut joins: impl FnMut(Own<'b, State<'m>>, &Among<'m, 'b>) -> Result<bool, NoTerm<'m>>,
) -> Result<(), NoTerm<'m>> {
    let mut is_new = true;
    while std::mem::take(&mut is_new) {
        for state in m.states() {
            if !*known.get(state) && joins(state, known)? {
                *known.get_mut(state) = true;
                is_new = true;
            }
        }
    }
    Ok(())
}

/// Whether every target state `step` may enter moves on from `state`:
/// into `known` when `has_end` is true, and out of `state` otherwise.
fn step_goes_on<'m, 'b>(
    step: Own<'b, StepRef<'m>>,
    state: Own<'b, State<'m>>,
    known: &Among<'m, 'b>,
    has_end: bool,
    may_be: &mut impl FnMut(Own<'b, States<'m>>, Own<'b, State<'m>>) -> bool,
) -> bool {
    let Some(set) = step.target_set() else {
        return step.exits();
    };
    let mut any = false;
    for to in set.members() {
        if set.chooses() && !may_be(set, to) {
            continue;
        }
        any = true;
        if if has_end {
            !*known.get(to)
        } else {
            to == state
        } {
            return false;
        }
    }
    any
}

/// The ways on of `m`, whose cases' guards are `guards`. `may_be` says whether
/// a state set that chooses may hold a state; `is_taken` says whether, whatever
/// holds in a state, some event takes one of some takers of its pairs.
///
/// # Errors
/// Why a part of its tables does not read.
pub(crate) fn ways_on<'m, 'b>(
    m: Branded<'m, 'b>,
    guards: &Guards<'m, 'b>,
    mut may_be: impl FnMut(Own<'b, States<'m>>, Own<'b, State<'m>>) -> bool,
    mut is_taken: impl FnMut(Own<'b, State<'m>>, Vec<Own<'b, Taker<'m>>>) -> bool,
) -> Result<WaysOn<'m>, NoTerm<'m>> {
    let has_end = m.machine().has_end();
    let possible = (guards, Level::Possible);
    let may_come = reached(&mut Chosen(true, &mut may_be), m, possible)?;
    let mut known = m.per_state(|state| state.may_stay());
    // One no case leaves is a finding of its own.
    for state in m.states() {
        *known.get_mut(state) |= !leaves(&mut Chosen(true, &mut may_be), state, possible)?;
    }
    if has_end {
        let comes = reached(&mut Chosen(false, &mut may_be), m, (guards, Level::Taken))?;
        let mut may_end = m.per_state(|state| *known.get(state));
        close(m, &mut may_end, |state, may_end| {
            for step in guards.cases(Level::Possible) {
                let ends = step.exits()
                    || step.target_set().is_some_and(|set| {
                        set.members()
                            .any(|to| (!set.chooses() || may_be(set, to)) && *may_end.get(to))
                    });
                if ends && from(&mut Chosen(true, &mut may_be), step, state)? {
                    return Ok(true);
                }
            }
            Ok(false)
        })?;
        let held = |state: &Own<'b, State<'m>>| *comes.get(*state) && !may_end.get(*state);
        if let Some(state) = m.states().find(held) {
            return Ok(WaysOn::NoneFrom(*state));
        }
    }
    // How many takers of each state were asked of last.
    let mut asked = m.per_state(|_| 0);
    close(m, &mut known, |state, known| {
        if !may_come.get(state) {
            return Ok(false);
        }
        let mut takers = Vec::new();
        for (step, taken) in guards.cases.iter() {
            let goes_on = step_goes_on(step, state, known, has_end, &mut may_be);
            let Some(taken) = taken.as_ref().filter(|_| goes_on) else {
                continue;
            };
            if !from(&mut Chosen(false, &mut may_be), step, state)? {
                continue;
            }
            match taken {
                Taken::Always => return Ok(true),
                Taken::Can if step.tests_its_event_alone() => return Ok(true),
                Taken::Can | Taken::Maybe(_) => {
                    takers.extend(step.takes().filter(|taker| taker.pair().state() == state));
                }
                Taken::Never => {}
            }
        }
        if takers.len() <= std::mem::replace(asked.get_mut(state), takers.len()) {
            return Ok(false);
        }
        Ok(is_taken(state, takers))
    })?;
    let untold = m
        .states()
        .filter(|state| *may_come.get(*state) && !known.get(*state));
    let untold: Vec<State<'m>> = untold.map(|state| *state).collect();
    if untold.is_empty() {
        return Ok(WaysOn::Each);
    }
    // One that a case with an error leaves may be left by it once that is read.
    let failed = guards.cases.iter().find_map(|(step, taken)| match taken {
        Some(Taken::Maybe(why @ NoTerm::Failed(_))) => (untold.iter())
            .any(|state| step.leaves(*state))
            .then(|| why.clone()),
        _ => None,
    });
    failed.map_or(Ok(WaysOn::Untold(untold)), Err)
}
