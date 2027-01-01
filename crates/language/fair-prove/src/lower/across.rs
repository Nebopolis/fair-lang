//! The goals across one step of a machine: a rule the step keeps, a
//! refinement of a place it writes, and whether the rules of its calls
//! can all hold where it is taken, of a machine's step or of a call of a
//! writing definition, the step of its op. The interpreter's session over the step says what
//! each means; the goal asks the solver and confirms its model.

use fair_interp::interp::handles::CallCheck;
use fair_interp::interp::readback::ReadBack;
use fair_interp::interp::recorded::Recorded;
use fair_interp::interp::session::{Across, Interpreting, Settle};
use fair_sema::model::declared::Promised;
use fair_sema::model::handles::{Kept, Refinement, StepRef};
use fair_sema::model::lifespan::{EndRefinement, EndRule};
use fair_sema::model::lone::{Lone, LoneRefinement, LoneRule};

use super::scope::Satisfied;
use super::steps::{confirmed, confirmed_taking, uncomputed};
use super::{Asking, Concluding, KeepsCalls, NoTerm, Solving, Source, Truth};
use crate::goal::KeepsLimit;
use crate::verdict::{Concluded, Evidence, UnmetCall, Witness};

/// The session across a step of the handle `H`, of the solver's domain.
type Session<'m, 'e, 's, H> = Interpreting<'m, Solving<'m, 'e, 's>, Across<'m, H>>;

/// Asks the solver whether the rule the session was opened from holds
/// after the step where it held before, or across the step where it reads
/// what the step leaves.
pub(crate) fn keeps<'m, 'e, 's, H: Kept<'m>>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
) -> Concluding<'m> {
    // A rule that serves the op the step takes states what the step does,
    // and the step was given it.
    if let Some(given) = s.serves(w.domain())
        && w.domain().gives(&given)
    {
        let used = [Source::Given(given)];
        return Ok(Concluded::Holds(Evidence::proved(&used)));
    }
    let asked = s.keeps(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        confirmed(read.breaks_kept(), true)?;
        Ok(Witness::Step(read.named()).assuming(assumed))
    })
}

/// Asks the solver whether the settle chain leaves `◇ P`'s predicate true
/// (given `P` before the chain when `assume_before` holds, or unconditionally
/// after the newest item otherwise).
pub(crate) fn keeps_settled<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Settle<'m>>,
) -> Concluding<'m> {
    let asked = s.keeps_settled(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        confirmed(read.breaks_settled(), true)?;
        Ok(Witness::Step(read.named()).assuming(assumed))
    })
}

/// Asks the solver whether the call of the writing definition the session
/// was opened across keeps the rule of its op. Whether its calls' rules can
/// all hold is the definition's own question ([`can_be_called`]).
pub(crate) fn definition_keeps<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Promised<'m>>,
) -> Concluding<'m> {
    let asked = s.keeps_op(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        confirmed(read.breaks_op(), true)?;
        Ok(Witness::Step(read.named()).assuming(assumed))
    })
}

/// Asks the solver whether the step the session was opened from keeps the
/// limit `asked` names, where it and the limits assumed held before it.
pub(crate) fn keeps_limit<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, StepRef<'m>>,
    asked: &KeepsLimit<'m>,
) -> Concluding<'m> {
    let kept = s.keeps_limit(&asked.limit, &asked.assumed, w.domain());
    w.decide(s, kept, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        Ok(Witness::Step(read.named()).assuming(assumed))
    })
}

/// Asks the solver whether the refinement the session was opened from
/// holds of the place after the step. A part of what the step writes that
/// no fact states keeps its type.
pub(crate) fn still_meets<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Refinement<'m>>,
) -> Concluding<'m> {
    let asked = s.still_meets(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        let met = read.still_meets();
        Witness::broken(met, || read.named()).map(|witness| witness.assuming(assumed))
    })
}

/// Asks the solver whether the step no machine takes the session was opened
/// across keeps the rule it was opened from.
pub(crate) fn keeps_alone<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, LoneRule<'m>>,
) -> Concluding<'m> {
    let asked = s.keeps_rule(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        confirmed(read.breaks_rule(), true)?;
        Ok(Witness::Step(read.named()).assuming(assumed))
    })
}

/// Asks the solver whether the step no machine takes the session was opened
/// across leaves the place its refinement names within it.
pub(crate) fn left_within<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, LoneRefinement<'m>>,
) -> Concluding<'m> {
    let asked = s.still_meets(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        let met = read.still_meets();
        Witness::broken(met, || read.named()).map(|witness| witness.assuming(assumed))
    })
}

/// Asks the solver whether the end step of a lifespan the session was opened
/// across keeps the rule it was opened from.
pub(crate) fn keeps_end<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, EndRule<'m>>,
) -> Concluding<'m> {
    let asked = s.keeps_rule(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        confirmed(read.breaks_rule(), true)?;
        Ok(Witness::Step(read.named()).assuming(assumed))
    })
}

/// Asks the solver whether the end step of a lifespan the session was opened
/// across leaves the place its refinement names within it.
pub(crate) fn end_within<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, EndRefinement<'m>>,
) -> Concluding<'m> {
    let asked = s.still_meets(w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        let met = read.still_meets();
        Witness::broken(met, || read.named()).map(|witness| witness.assuming(assumed))
    })
}

/// What asks one question of a step where it is taken as a truth says.
type AskedWhere<'m, 'e, 's, H> =
    fn(&mut Asking<'m, 'e, 's>, &mut Session<'m, 'e, 's, H>, Truth<'m, 's>) -> Concluding<'m>;

/// What one question asks of the rules that say what a step does.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OfCalls<'c, 'm> {
    /// That the rules this is of state each place and result they limit, which no solver
    /// is asked.
    Said(&'c CallCheck<'m>),
    /// That a `do` list says the order of each two calls, where it matters.
    Order,
    /// That what this is of holds in every state where the step reaches it.
    Met(&'c CallCheck<'m>),
    /// That all of them hold together in some state, or the machine never takes the step.
    Together,
    /// That all of them hold together in some state, of a step no machine takes.
    Alone,
}

/// What `asks` says of the step the session was opened across.
pub(crate) fn of_calls<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    asks: OfCalls<'_, 'm>,
) -> Concluding<'m> {
    match asks {
        OfCalls::Said(check) => {
            (s.call_precondition(check, w.domain())).map(|_| Concluded::Holds(Evidence::Unstated))
        }
        OfCalls::Order => in_order(w, s),
        OfCalls::Met(check) => call_precondition(w, s, check),
        OfCalls::Together => on_each_event(w, s, together),
        OfCalls::Alone => on_each_event(w, s, alone),
    }
}

/// Asks the solver what `asks` says of the step on each event it takes.
fn on_each_event<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    asks: AskedWhere<'m, 'e, 's, H>,
) -> Concluding<'m> {
    let (mut by, mut open) = (Vec::new(), None);
    for taken in s.taken_on_each(w.domain()) {
        match asks(w, s, taken) {
            Ok(Concluded::Holds(evidence)) => by.push(evidence),
            Ok(broken) => return Ok(broken),
            Err(why) => open = open.or(Some(why)),
        }
    }
    open.map_or_else(|| Ok(Concluded::Holds(Evidence::all(&by))), Err)
}

/// Asks the solver whether the rules of a step no machine takes can all hold together where
/// `taken` does.
fn alone<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    taken: Truth<'m, 's>,
) -> Concluding<'m> {
    let kept = w.satisfy(s, taken, KeepsCalls::Kept, |read, _| {
        confirmed_taking(read.can_be_taken(true)).map(drop)
    })?;
    Ok(match kept {
        Satisfied::Cannot(used) => Concluded::Breaks(Witness::contradicts_stated(&used)),
        Satisfied::Can => Concluded::Holds(Evidence::Satisfied),
    })
}

/// Asks the solver whether the rules of a machine's step can all hold together where `taken`
/// does. Where the step is never taken, they do.
fn together<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    taken: Truth<'m, 's>,
) -> Concluding<'m> {
    let kept = w.satisfy(s, taken.clone(), KeepsCalls::Kept, |read, _| {
        confirmed_taking(read.can_be_taken(true)).map(drop)
    })?;
    let Satisfied::Cannot(used) = kept else {
        return Ok(Concluded::Holds(Evidence::Satisfied));
    };
    let contradicts = Witness::contradicts(&used);
    // Where they cannot, the step is never taken or its calls' rules contradict.
    let left = w.satisfy(s, taken, KeepsCalls::Left, |read, _| {
        confirmed_taking(read.taken(false)).map(drop)
    })?;
    Ok(match left {
        Satisfied::Cannot(used) => Concluded::Holds(Evidence::proved(&used)),
        Satisfied::Can => Concluded::Breaks(contradicts),
    })
}

/// Asks the solver whether some state allows the call that the step no machine takes is.
pub(crate) fn can_be_called<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Lone<'m>>,
    before: &CallCheck<'m>,
) -> Concluding<'m> {
    let given = s.call_precondition(before, w.domain());
    let said = w.satisfy(s, given, KeepsCalls::Kept, |read, _| {
        confirmed_taking(read.taken_for_call(before)).map(drop)
    })?;
    Ok(match said {
        Satisfied::Cannot(used) => Concluded::Breaks(Witness::contradicts_stated(&used)),
        Satisfied::Can => Concluded::Holds(Evidence::Satisfied),
    })
}

/// What `read` reads where the step the session was opened from is the one `of`
/// records, which the solver is asked: none where no value of what that leaves
/// out lets it be.
pub(crate) fn may_be<'m, 'e, 's, T>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, StepRef<'m>>,
    of: &Recorded<'m>,
    read: impl Fn(&mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Across<'m, StepRef<'m>>>) -> T,
) -> Result<Option<T>, NoTerm<'m>> {
    let asked = s.is_recorded(of, w.domain());
    let mut found = None;
    let said = w.satisfy(s, asked, KeepsCalls::Kept, |model, _| {
        confirmed_taking(model.can_be_taken(true))?;
        confirmed(model.is_recorded(of), true)?;
        found = Some(read(model));
        Ok(())
    })?;
    Ok(match said {
        Satisfied::Can => found,
        Satisfied::Cannot(_) => None,
    })
}

/// Asks the solver whether what the rules `check` is of ask holds in every
/// state where the step reaches it.
fn call_precondition<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    check: &CallCheck<'m>,
) -> Concluding<'m> {
    let asked = s.call_precondition(check, w.domain());
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken_for_call(check))?;
        let breaks =
            (read.breaks_call_precondition(check)).map_err(|(rules, why)| match rules {
                Some(rules) => uncomputed(rules, why),
                None => why.into(),
            })?;
        let Some(breaks) = breaks else {
            return Err(NoTerm::UNCONFIRMED);
        };
        Ok(Witness::UnmetCalls {
            first: UnmetCall::of(check, breaks, (read.named(), assumed)),
            rest: Box::default(),
        })
    })
}

/// Asks the solver whether a `do` list says the order of each two calls the
/// step makes both of, where the order changes what the step leaves.
fn in_order<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
) -> Concluding<'m> {
    let asked = s.is_ordered(w.domain());
    w.decide_made(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        let Some(clash) = read.clash()? else {
            return Err(NoTerm::UNCONFIRMED);
        };
        Ok(Witness::Unordered(clash, read.named()).assuming(assumed))
    })
}
