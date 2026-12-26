//! The goals across one step of a machine: a rule the step keeps, a
//! refinement of a place it writes, and whether the rules of its calls
//! can all hold where it is taken, of a machine's step or of a call of a
//! writing definition, the step of its op. The interpreter's session over the step says what
//! each means; the goal asks the solver and confirms its model.

use fair_interp::interp::handles::CallCheck;
use fair_interp::interp::session::{Across, Interpreting};
use fair_interp::interp::theory::Theory as _;
use fair_sema::model::declared::{Declared, Promised, kind};
use fair_sema::model::handles::{DefinitionRefinement, Kept, Refinement, StepRef};

use super::scope::Satisfied;
use super::steps::{confirmed, confirmed_taking};
use super::{Asking, Concluding, KeepsCalls, NoTerm, Solving, Source};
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
    todo!()
}

/// Asks the solver whether the call of the writing definition the session
/// was opened across keeps the rule of its op. Whether its calls' rules can
/// all hold is the definition's own question ([`definition_can_take`]).
pub(crate) fn definition_keeps<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Promised<'m>>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether the step the session was opened from keeps the
/// limit `asked` names, where it and the limits assumed held before it.
pub(crate) fn keeps_limit<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, StepRef<'m>>,
    asked: &KeepsLimit<'m>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether the refinement the session was opened from
/// holds of the place after the step. A part of what the step writes that
/// no fact states keeps its type.
pub(crate) fn still_meets<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Refinement<'m>>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether the call of the writing definition the session
/// was opened across leaves the place its refinement names within it.
pub(crate) fn left_within<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, DefinitionRefinement<'m>>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether the rules of the step's calls can all hold
/// where the step is taken. A step that is never taken holds.
pub(crate) fn can_take<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, StepRef<'m>>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether the rules of the calls of the writing
/// definition the session was opened across can all hold. It is called
/// from every value of its provider and every input, so one whose rules
/// cannot all hold is called nowhere, which breaks it, naming its own
/// rules among them.
pub(crate) fn definition_can_take<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, Declared<'m, kind::Answer>>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether the preconditions extracted for `check` hold in
/// every state where the step reaches `check`.
pub(crate) fn call_precondition<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    check: &CallCheck<'m>,
) -> Concluding<'m> {
    todo!()
}

/// Asks the solver whether a `do` list says the order of each two calls the
/// step makes both of, where the order changes what the step leaves.
pub(crate) fn in_order<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
) -> Concluding<'m> {
    todo!()
}

/// Whether the rules of the calls of the step the session was opened
/// across can all hold with its taking, or break as `cannot` says of the
/// givens that cannot.
fn calls_hold<'m, 'e, 's, H: Clone>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Session<'m, 'e, 's, H>,
    cannot: fn(&[Source<'m>]) -> Witness<'m>,
) -> Concluding<'m> {
    todo!()
}
