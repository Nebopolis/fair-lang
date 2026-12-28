//! The things one condition says, each of which can be asked alone. A type's condition is
//! often one call of a function that says many things of a text, and many things asked at
//! once take a search more work than each of them does.

use fair_names::symbols::{Callable, Generic};
use fair_sema::model::Modelled;
use fair_terms::{Callee, Form, TermRef};
use fair_types::asks::RefineId;

use super::calls::bound_to;
use super::forms::undecided_limits;
use super::interpreted::Interpreted;
use super::laws::LawTable;
use super::session::{Session, Truthful};
use super::theory::World;

/// How deep in the functions a condition calls what it says is looked for.
const DEEP: usize = 4;

/// The function that `term` calls, where what the call says is what its body says.
fn called(model: &Modelled, laws: &LawTable, term: TermRef<'_>, deep: usize) -> Option<Callable> {
    let of = match term.form() {
        Form::Call(Callee::Fn(of), ..) => Callable::Fn(of),
        Form::Call(Callee::Method(of), ..) => Callable::Method(of),
        _ => return None,
    };
    let body = model.bodies().open(of).ok().flatten()?;
    let is_read = undecided_limits(body.root()).is_none() && !laws.recursive(of);
    (is_read && deep < DEEP).then_some(of)
}

/// How many things `term` says: each side of an `∧`, and each that the body of a function
/// it calls says.
fn count(model: &Modelled, laws: &LawTable, term: TermRef<'_>, deep: usize) -> usize {
    let each = term.conjuncts();
    if each.len() > 1 {
        return each.iter().map(|one| count(model, laws, *one, deep)).sum();
    }
    let body = called(model, laws, term, deep)
        .and_then(|of| model.bodies().open(of).ok().flatten())
        .map(|body| count(model, laws, body.root(), deep + 1));
    body.unwrap_or(1)
}

impl Interpreted {
    /// How many things the refinement `refine` says of a value.
    #[must_use]
    pub fn says(&self, refine: RefineId) -> usize {
        let model = self.model();
        let condition = model.bodies().open(refine).ok().flatten();
        condition.map_or(1, |condition| {
            count(model, self.laws(), condition.root(), 0)
        })
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The truth of the thing at `nth` of those that `term` says, in the frame on top.
    pub(super) fn said_alone(
        &mut self,
        term: TermRef<'m>,
        (nth, deep): (usize, usize),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let (model, laws) = (self.model, self.within.laws());
        let each = term.conjuncts();
        if each.len() > 1 {
            let mut before = nth;
            for one in each {
                let says = count(model, laws, one, deep);
                if before < says {
                    return self.said_alone(one, (before, deep), w);
                }
                before -= says;
            }
            return Ok(w.truth_of(true));
        }
        let (Some(of), Form::Call(_, _, args)) = (called(model, laws, term, deep), term.form())
        else {
            return self.truth_term(term, w);
        };
        let Ok(Some(body)) = model.bodies().open(of) else {
            return self.truth_term(term, w);
        };
        let mut passed = Vec::with_capacity(args.len());
        for arg in &args {
            passed.push((*arg, self.meant(*arg, w)?));
        }
        let bound = bound_to(&body.params(), &passed, w);
        self.call_frame((Generic::from(of), term), None, bound, |s| {
            s.said_alone(body.root(), (nth, deep + 1), w)
        })
    }
}
