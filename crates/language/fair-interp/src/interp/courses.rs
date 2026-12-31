//! What a function that no body gives gives over any distance. A search meets a few calls,
//! so a rule of one step says nothing of two calls that lie many steps apart. Where each
//! step is shown to go one way, so does what lies between any two calls, by induction.

use fair_names::symbols::{Callable, Group as _};
use fair_syntax::NodeRef;
use fair_terms::{LawHead as Head, ReadBy};
use fair_types::kind::TyId;

use super::handles::{AtTypes, Given, GivenOf, Why};
use super::laws::{Defined, LawRead, PromisedCall, gives_value};
use super::session::{Keeps, Meaning, Meant, Opens, Session, Truthful};
use super::sorts::Shape;
use super::suits::{UNREAD, marks};
use super::theory::World;
use super::truths;

/// How what a call gives goes as one number it takes grows. False lies below true.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Goes {
    Level,
    Up,
    Down,
}

/// That what calls of one function give goes one way as the int at one of its places grows,
/// all else they take the same.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Course {
    of: Callable,
    nth: usize,
    goes: Goes,
}

impl Course {
    /// The function it is of.
    pub(super) const fn of(self) -> Callable {
        self.of
    }
}

/// What a law says of the values of its variables, and what each call it is met by takes.
type Said<T, V> = Result<(T, Vec<Vec<V>>), Why>;

impl<'m, W: World<'m>> Session<'m, W> {
    /// The courses that the functions with no body may take which the goal, or a law it is
    /// given, applies: for each int one takes, those that say most first. None where nothing
    /// ties two calls of one function.
    pub fn courses(&mut self) -> Vec<Vec<Course>> {
        let (model, laws) = (self.model, self.within.laws());
        if !laws.ties(&self.memo.applied) {
            return Vec::new();
        }
        let applied = self.memo.applied.iter().filter_map(|of| Callable::of(*of));
        let is_open = |of: &Callable| {
            !gives_value(model.bodies(), *of)
                && !laws.reads_state(*of)
                && !self.unsaid.contains(&of.symbol())
                && model.signed().names().symbols().is_design(of.symbol())
                && (model.signed().names().symbols())
                    .type_params_of((*of).into())
                    .is_empty()
        };
        let mut open: Vec<Callable> = applied.filter(is_open).collect();
        open.sort_unstable_by_key(|of| of.symbol());
        let mut courses = Vec::new();
        for of in open {
            let Some(call) = self.promised_call(of) else {
                continue;
            };
            let gives = self.shape(call.gives);
            let is_ordered =
                gives.is_ok_and(|of| matches!(*of, Shape::Int | Shape::Ratio | Shape::Truth));
            let goes: &[Goes] = if is_ordered {
                &[Goes::Level, Goes::Up, Goes::Down]
            } else {
                &[Goes::Level]
            };
            for (nth, ty) in call.takes.iter().enumerate() {
                if self.shape(*ty).is_ok_and(|of| matches!(*of, Shape::Int)) {
                    let each = goes.iter().map(|goes| Course {
                        of,
                        nth,
                        goes: *goes,
                    });
                    courses.push(each.collect());
                }
            }
        }
        courses
    }

    /// From now on, the goal is given what each of `courses` says, once [`Self::steps_go`]
    /// was shown of it.
    pub fn give_courses(&mut self, courses: &[Course]) {
        self.courses = courses.to_vec();
    }

    /// That each step goes as `course` says: from any input to the next one up, where one
    /// further up is an input too, which the next one is then as well.
    pub fn steps_go(&mut self, course: Course, w: &mut W) -> W::Truth {
        self.at_any_input(AtTypes::any(course.of), w, |s, (call, args, at), w| {
            let ty = *call.takes.get(course.nth).ok_or(UNREAD)?;
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(s.value(arg.clone(), w)?);
            }
            let over = s.over_values(ty, at, w)?;
            let scope = s.plain_scope(at);
            let mut holds = |w: &mut W, further: &[W::Value]| -> W::Truth {
                s.in_member_truth(&scope, &[], w, |s, w| {
                    let from = values.get(course.nth).ok_or(UNREAD)?.clone();
                    let further = further.first().ok_or(UNREAD)?.clone();
                    let sort = s.sort_of(ty, w)?;
                    let one = w.number(1.into(), &sort);
                    let next = w.add(from.clone(), one, &sort);
                    let is_below = w.less(from, further, &sort);
                    let input = Meant::answer(next.clone(), ty, w)?;
                    let is_input = s.of_type(&input, ty, at, w)?.into_truth(w)?;
                    let goes = s.goes(course, call, (&values, next), at, w)?;
                    let holds = w.and(is_input, goes);
                    Ok(w.implies(is_below, holds))
                })
            };
            Ok(w.every(over, 1, &mut holds))
        })
    }

    /// Gives the domain what `course` says of any two calls, and of each call and those at
    /// the numbers where what is stated of it changes, which a search would not name.
    pub(super) fn course_given(&mut self, course: Course, w: &mut W) {
        if !self.memo.laws.insert(Defined::Course(course)) {
            return;
        }
        let node = self.model.signed().names().symbols();
        let node = node.node(course.of.symbol());
        let (Some(call), Some(at)) = (self.promised_call(course.of), node) else {
            return;
        };
        let Some(ty) = call.takes.get(course.nth).copied() else {
            return;
        };
        let both: Vec<TyId> = call.takes.iter().copied().chain([ty]).collect();
        self.course_law((course, &both, at), w, |s, vars, w| {
            let (further, from) = vars.split_last().ok_or(UNREAD)?;
            let goes = s.goes_to(course, &call, (from, further.clone()), at, w)?;
            let then = at_place(course, from, further);
            Ok((goes, vec![from.to_vec(), then]))
        });
        let named = [course.of.symbol()];
        let rules = self.within.laws().stating(&named);
        let marks = marks(self.model, (course.of, course.nth), rules);
        self.course_law((course, &call.takes, at), w, |s, values, w| {
            let own = values.get(course.nth).ok_or(UNREAD)?;
            let mut all = Vec::with_capacity(2 * marks.len());
            for mark in &marks {
                let Some(mark) = s.beside_at(mark, &[], ty, w)? else {
                    continue;
                };
                let mark = s.value(mark, w)?;
                let from = at_place(course, values, &mark);
                all.push(s.goes_to(course, &call, (values, mark), at, w)?);
                all.push(s.goes_to(course, &call, (&from, own.clone()), at, w)?);
            }
            Ok((truths::all(all, w), vec![values.to_vec()]))
        });
    }

    /// Gives the domain the law of `course` over a variable of each of `takes`, that what
    /// `says` holds of them, wherever the calls at the values it names with it are met.
    fn course_law(
        &mut self,
        (course, takes, at): (Course, &[TyId], NodeRef),
        w: &mut W,
        says: impl Fn(&mut Self, &[W::Value], &mut W) -> Said<W::Truth, W::Value>,
    ) {
        let head = self.head().under(Opens::Law);
        let sorts = self.framed(head.clone(), Vec::new(), |s| {
            (takes.iter())
                .map(|ty| s.sort_of(*ty, w))
                .collect::<Result<Vec<_>, Why>>()
        });
        let (Ok(sorts), Some(call)) = (sorts, self.promised_call(course.of)) else {
            return;
        };
        let given = Given::new(GivenOf::Law(Defined::Course(course)), None, self.model);
        let mut law = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let frame = (head.clone(), Vec::new());
            let read = self.within(frame, Keeps::Reads, at, w, |s, w| {
                let (typed, (holds, met)) = s.where_stated((vars, takes), &[], at, w, |s, w| {
                    let (holds, calls) = says(s, vars, w)?;
                    let mut met = Vec::with_capacity(calls.len());
                    for values in calls {
                        let applied = s.called_at(&call, &values, at, w)?;
                        met.push(s.value(applied, w)?);
                    }
                    Ok((holds, met))
                })?;
                Ok((w.implies(typed, holds), vec![met]))
            });
            read.unwrap_or_else(|_: Why| (w.truth_of(true), Vec::new()))
        };
        w.law(&[], &sorts, &mut law, false, given);
    }

    /// That what `call` gives at `from` and with `to` in the place `course` names goes as
    /// it says, where both are inputs and `to` is no lower.
    fn goes_to(
        &mut self,
        course: Course,
        call: &PromisedCall,
        (from, to): (&[W::Value], W::Value),
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let ty = *call.takes.get(course.nth).ok_or(UNREAD)?;
        let own = from.get(course.nth).ok_or(UNREAD)?.clone();
        let sort = self.sort_of(ty, w)?;
        let is_above = w.at_most(own.clone(), to.clone(), &sort);
        let are_inputs = self.each_of_its_type(&[own, to.clone()], &[ty, ty], at, w)?;
        let applies = w.and(is_above, are_inputs);
        let goes = self.goes(course, call, (from, to), at, w)?;
        Ok(w.implies(applies, goes))
    }

    /// That what `call` gives at `from` and with `to` in the place `course` names goes as
    /// it says.
    fn goes(
        &mut self,
        course: Course,
        call: &PromisedCall,
        (from, to): (&[W::Value], W::Value),
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let first = self.called_at(call, from, at, w)?;
        let then = self.called_at(call, &at_place(course, from, &to), at, w)?;
        if course.goes == Goes::Level {
            return self.equal(first, then, at, w);
        }
        let (low, high) = if course.goes == Goes::Down {
            (then, first)
        } else {
            (first, then)
        };
        if matches!(*self.shape(call.gives)?, Shape::Truth) {
            let (low, high) = (low.into_truth(w)?, high.into_truth(w)?);
            return Ok(w.implies(low, high));
        }
        let sort = self.sort_of(call.gives, w)?;
        let (low, high) = (self.value(low, w)?, self.value(high, w)?);
        Ok(w.at_most(low, high, &sort))
    }

    /// What `call` gives at `values`, met as a term's own call of it is: by each law that
    /// speaks of it, and with what it promises.
    fn called_at(
        &mut self,
        call: &PromisedCall,
        values: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let seen = self.meet(Head::Call(call.of), values.to_vec());
        let applied = self.applied_at(call, values, at, w)?;
        self.met_as(seen, &applied, w);
        if self.may_rest_on(ReadBy::from(call.of)) {
            self.ask_law(Defined::Promised(self.at_types(call.of, None)));
        }
        Ok(applied)
    }
}

/// `values` with `to` in the place `course` names.
fn at_place<V: Clone>(course: Course, values: &[V], to: &V) -> Vec<V> {
    let each = values.iter().enumerate();
    each.map(|(nth, own)| if nth == course.nth { to } else { own }.clone())
        .collect()
}
