//! The goals across one step of a machine: a rule the step keeps, a
//! refinement of a place it writes, and whether the rules of its calls
//! can all hold where it is taken, of a machine's step or of a call of a
//! writing definition, the step of its op. The interpreter's session over the step says what
//! each means; the goal asks the solver and confirms its model.

use std::collections::BTreeSet;

use fair_interp::interp::handles::CallCheck;
use fair_interp::interp::readback::ReadBack;
use fair_interp::interp::recorded::Recorded;
use fair_interp::interp::session::{Across, Interpreting};
use fair_interp::interp::theory::Theory as _;
use fair_sema::model::declared::Promised;
use fair_sema::model::handles::{Kept, Refinement, StepRef};
use fair_sema::model::lone::{Lone, LoneRefinement, LoneRule};

use super::scope::Satisfied;
use super::steps::{confirmed, confirmed_taking};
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

/// Asks the solver whether the call of the writing definition the session
/// was opened across keeps the rule of its op. Whether its calls' rules can
/// all hold is the definition's own question ([`can_take_alone`]).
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
    w.decide_stated(s, asked, |read, _| {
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
    w.decide_stated(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken(true))?;
        let met = read.still_meets();
        Witness::broken(met, || read.named()).map(|witness| witness.assuming(assumed))
    })
}

/// Asks the solver whether the rules of the step's calls can all hold
/// where the step is taken, on each event it takes. They can on the events
/// `by_runs`, by number, that a run takes it on, where the solver leaves it open.
pub(crate) fn can_take<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, StepRef<'m>>,
    by_runs: &BTreeSet<usize>,
) -> Concluding<'m> {
    if !s.states_calls(w.domain()) {
        return Ok(Concluded::Holds(Evidence::Unstated));
    }
    let (mut by, mut open) = (Vec::new(), None);
    for (nth, taken) in s.taken_on_each(w.domain()).into_iter().enumerate() {
        match can_take_where(w, s, taken) {
            Ok(Concluded::Holds(evidence)) => by.push(evidence),
            Ok(broken) => return Ok(broken),
            Err(NoTerm::Undecided(_)) if by_runs.contains(&nth) => by.push(Evidence::Satisfied),
            Err(why) => open = open.or(Some(why)),
        }
    }
    if let Some(why) = open {
        return Err(why);
    }
    let is_taken = by.iter().any(|one| matches!(one, Evidence::Satisfied));
    Ok(Concluded::Holds(if is_taken {
        Evidence::Satisfied
    } else {
        Evidence::all(&by)
    }))
}

/// Asks the solver whether the rules of the step's calls can all hold where
/// `taken` does. Where the step is never taken so, it holds.
fn can_take_where<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, StepRef<'m>>,
    taken: Truth<'m, 's>,
) -> Concluding<'m> {
    let kept = calls_hold(w, s, taken.clone(), Witness::contradicts)?;
    let Concluded::Breaks(contradicts) = kept else {
        return Ok(kept);
    };
    // Where they cannot, the step is never taken or its calls' rules contradict.
    let left = w.satisfy(s, taken, KeepsCalls::Left, |read, _| {
        confirmed_taking(read.taken(false)).map(drop)
    })?;
    Ok(match left {
        Satisfied::Cannot(used) => Concluded::Holds(Evidence::proved(&used)),
        Satisfied::Can => Concluded::Breaks(contradicts),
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

/// Asks the solver whether the rules of the step no machine takes the
/// session was opened across can all hold. One whose rules cannot is taken
/// nowhere, which breaks it, naming its own rules among them.
pub(crate) fn can_take_alone<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Lone<'m>>,
) -> Concluding<'m> {
    if !s.states_calls(w.domain()) {
        return Ok(Concluded::Holds(Evidence::Unstated));
    }
    let always = w.domain().truth_of(true);
    calls_hold(w, s, always, Witness::contradicts_stated)
}

/// Asks the solver whether the preconditions extracted for `check` hold in
/// every state where the step reaches `check`.
pub(crate) fn call_precondition<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    check: &CallCheck<'m>,
) -> Concluding<'m> {
    let Some(asked) = s.call_precondition(check, w.domain()) else {
        return Ok(Concluded::Holds(Evidence::Satisfied));
    };
    w.decide(s, asked, |read, _| {
        let assumed = confirmed_taking(read.taken_for_call(check))?;
        confirmed(read.breaks_call_precondition(check), true)?;
        Ok(Witness::UnmetCalls {
            first: UnmetCall {
                callee: check.said(),
                reads: read.named(),
                assumed,
            },
            rest: Box::default(),
        })
    })
}

/// Asks the solver whether a `do` list says the order of each two calls the
/// step makes both of, where the order changes what the step leaves.
pub(crate) fn in_order<'m, 'e, 's, H: Clone>(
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

/// Whether the rules of the calls of the step the session was opened
/// across can all hold with its taking where `taken` does, or break as
/// `cannot` says of the givens that cannot.
fn calls_hold<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    taken: Truth<'m, 's>,
    cannot: fn(&[Source<'m>]) -> Witness<'m>,
) -> Concluding<'m> {
    let kept = w.satisfy(s, taken, KeepsCalls::Kept, |read, _| {
        confirmed_taking(read.can_be_taken(true)).map(drop)
    })?;
    Ok(match kept {
        Satisfied::Cannot(used) => Concluded::Breaks(cannot(&used)),
        Satisfied::Can => Concluded::Holds(Evidence::Satisfied),
    })
}
