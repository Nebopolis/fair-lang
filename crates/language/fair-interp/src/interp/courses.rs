//! What a function that no body gives gives over any distance. A search meets a few calls,
//! so a rule of one step says nothing of two calls that lie many steps apart. Where each
//! step is shown to go one way, so does what lies between any two calls, by induction. That
//! holds as much within a part of the ints, where not every step goes so.

use fair_names::symbols::{Callable, Group as _};
use fair_syntax::NodeRef;
use fair_terms::{LawHead as Head, ReadBy};
use fair_types::kind::TyId;

use super::bounds::{Part, Places};
use super::handles::{Given, GivenOf, Why};
use super::laws::{Defined, LawRead, PromisedCall, gives_value};
use super::session::{Keeps, Meaning, Meant, Opens, Session, Truthful};
use super::sorts::Shape;
use super::suits::UNREAD;
use super::theory::World;
use super::truths;

/// How what a call gives goes as one number it takes grows. False lies below true.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Goes {
    Level,
    Up,
    Down,
}

/// That what calls of one function give goes one way as the int at one of its places grows
/// within a part of the ints, all else they take the same.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Course {
    of: Callable,
    nth: usize,
    goes: Goes,
    part: Part,
}

/// The courses that calls may take, for each int one takes and each part of the ints: those
/// that say most first.
#[derive(Default)]
pub struct Courses {
    /// Over all ints.
    pub whole: Vec<Vec<Course>>,
    /// Within the parts that what is stated of the calls sets apart.
    pub parts: Vec<Vec<Course>>,
}

/// A course, a call of its function where that is declared, and the places that part the ints.
struct Followed<'c, 'm> {
    course: Course,
    call: &'c PromisedCall,
    places: &'c Places<'m>,
    at: NodeRef,
}

impl Course {
    /// The function it is of.
    pub(super) const fn of(self) -> Callable {
        self.of
    }

    /// Whether it says all that `other` does.
    #[must_use]
    pub fn covers(self, other: Course) -> bool {
        (self.of, self.nth, self.part) == (other.of, other.nth, Part::default())
            && (self.goes == Goes::Level || self.goes == other.goes)
    }

    /// `found` with parts that follow each other as one: what goes up in some of them and
    /// stays level in the others goes up from the first to the last.
    #[must_use]
    pub fn joined(found: &[Course]) -> Vec<Course> {
        let mut joined = Vec::new();
        for goes in [Goes::Level, Goes::Up, Goes::Down] {
            let is_so = |one: &&Course| one.goes == goes || one.goes == Goes::Level;
            let follows = |had: &Course, next: &Course| {
                let same = (had.of, had.nth) == (next.of, next.nth);
                same && had.part.to.is_some() && had.part.to == next.part.from
            };
            let so: Vec<Course> = found.iter().filter(is_so).copied().collect();
            for run in so.chunk_by(follows) {
                let [first, ..] = run else { continue };
                let part = Part {
                    from: first.part.from,
                    to: run.last().and_then(|last| last.part.to),
                };
                if run.iter().any(|one| one.goes == goes) {
                    joined.push(Course {
                        goes,
                        part,
                        ..*first
                    });
                }
            }
        }
        joined
    }
}

/// What a law says of the values of its variables, and what each call it is met by takes.
type Said<T, V> = Result<(T, Vec<Vec<V>>), Why>;

impl<'m, W: World<'m>> Session<'m, W> {
    /// The courses that the functions with no body may take which the goal, or a law it is
    /// given, applies: none where nothing ties two calls of one function.
    pub fn courses(&mut self) -> Courses {
        let mut courses = Courses::default();
        let (model, laws) = (self.model, self.within.laws());
        if !laws.ties(&self.memo.applied) {
            return courses;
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
                    let within = |part: Part| {
                        let each = goes.iter().map(|goes| Course {
                            of,
                            nth,
                            goes: *goes,
                            part,
                        });
                        each.collect()
                    };
                    courses.whole.push(within(Part::default()));
                    let parts = self.places(of, nth).parts();
                    courses.parts.extend(parts.into_iter().map(within));
                }
            }
        }
        courses
    }

    /// The places where what is stated of a call of `of` starts or stops to hold as its input
    /// `nth` grows.
    fn places(&self, of: Callable, nth: usize) -> Places<'m> {
        let rules = self.within.laws();
        let named = [of.symbol()];
        Places::of(self.within, (of, nth), rules.stating(&named))
    }

    /// From now on, the goal is given what each of `courses` says, once [`Self::steps_go`]
    /// was shown of it.
    pub fn give_courses(&mut self, courses: &[Course]) {
        self.courses = courses.to_vec();
    }

    /// That each step goes as `course` says: from any input of its part to the next one up,
    /// where one further up is an input there too, which the next one is then as well. Where
    /// the next part may go on, the end is an input, or no step would lead over it.
    pub fn steps_go(&mut self, course: Course, w: &mut W) -> W::Truth {
        let places = self.places(course.of, course.nth);
        self.at_any_input(course.of, w, |s, (call, args, at), w| {
            let by = Followed {
                course,
                call,
                places: &places,
                at,
            };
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
                    let is_below = w.less(from.clone(), further.clone(), &sort);
                    let is_in_part = s.lies_in_part(&by, &values, (from, further), w)?;
                    let applies = w.and(is_below, is_in_part);
                    let input = Meant::answer(next.clone(), ty, w)?;
                    let is_input = s.of_type(&input, ty, at, w)?.into_truth(w)?;
                    let goes = s.goes(&by, (&values, next), w)?;
                    let holds = w.and(is_input, goes);
                    let mut all = vec![w.implies(applies, holds)];
                    for end in places.joints(course.part) {
                        let end = s.placed((&places, end), (call, course.nth), &values, w)?;
                        let end = Meant::answer(end, ty, w)?;
                        all.push(s.of_type(&end, ty, at, w)?.into_truth(w)?);
                    }
                    Ok(truths::all(all, w))
                })
            };
            Ok(w.every(over, 1, &mut holds))
        })
    }

    /// Gives the domain what `course` says of any two calls, and of each call and those at
    /// the places where what is stated of it starts or stops to hold. A search would not name
    /// those, and what is stated at any int reaches the call where what one of them meets does.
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
        let places = self.places(course.of, course.nth);
        let by = Followed {
            course,
            call: &call,
            places: &places,
            at,
        };
        let both: Vec<TyId> = call.takes.iter().copied().chain([ty]).collect();
        self.course_law((course, &both, at), w, |s, vars, w| {
            let (further, from) = vars.split_last().ok_or(UNREAD)?;
            let goes = s.goes_to(&by, (from, further.clone()), w)?;
            let then = at_place(course, from, further);
            Ok((goes, vec![from.to_vec(), then]))
        });
        self.course_law((course, &call.takes, at), w, |s, values, w| {
            let own = values.get(course.nth).ok_or(UNREAD)?;
            let mut all = Vec::new();
            for place in places.of_part(course.part) {
                let other = s.placed((&places, place), (&call, course.nth), values, w)?;
                let from = at_place(course, values, &other);
                all.push(s.goes_to(&by, (values, other), w)?);
                all.push(s.goes_to(&by, (&from, own.clone()), w)?);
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
                let typed = s.each_of_its_type(vars, takes, at, w)?;
                let (holds, calls) = says(s, vars, w)?;
                let mut met = Vec::with_capacity(calls.len());
                for values in calls {
                    let applied = s.called_at(&call, &values, at, w)?;
                    met.push(s.value(applied, w)?);
                }
                Ok((w.implies(typed, holds), vec![met]))
            });
            read.unwrap_or_else(|_: Why| (w.truth_of(true), Vec::new()))
        };
        w.law(&[], &sorts, &mut law, false, given);
    }

    /// Whether the ints from `low` to `high` lie in the part that the course `by` names, for
    /// a call at `args`.
    fn lies_in_part(
        &mut self,
        by: &Followed<'_, 'm>,
        args: &[W::Value],
        (low, high): (W::Value, W::Value),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let (sort, asked) = (w.int_sort(), (by.call, by.course.nth));
        let mut all = Vec::new();
        if let Some(from) = by.course.part.from {
            let from = self.placed((by.places, from), asked, args, w)?;
            all.push(w.at_most(from, low, &sort));
        }
        if let Some(to) = by.course.part.to {
            let to = self.placed((by.places, to), asked, args, w)?;
            all.push(w.at_most(high, to, &sort));
        }
        Ok(truths::all(all, w))
    }

    /// That what the call gives at `from` and with `to` in the place the course `by` names
    /// goes as it says, where both are inputs in its part and `to` is no lower.
    fn goes_to(
        &mut self,
        by: &Followed<'_, 'm>,
        (from, to): (&[W::Value], W::Value),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let ty = *by.call.takes.get(by.course.nth).ok_or(UNREAD)?;
        let own = from.get(by.course.nth).ok_or(UNREAD)?.clone();
        let sort = self.sort_of(ty, w)?;
        let is_above = w.at_most(own.clone(), to.clone(), &sort);
        let is_in_part = self.lies_in_part(by, from, (own.clone(), to.clone()), w)?;
        let are_inputs = self.each_of_its_type(&[own, to.clone()], &[ty, ty], by.at, w)?;
        let applies = truths::all(vec![is_above, is_in_part, are_inputs], w);
        let goes = self.goes(by, (from, to), w)?;
        Ok(w.implies(applies, goes))
    }

    /// That what the call gives at `from` and with `to` in the place the course `by` names
    /// goes as it says.
    fn goes(
        &mut self,
        by: &Followed<'_, 'm>,
        (from, to): (&[W::Value], W::Value),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let Followed {
            course, call, at, ..
        } = *by;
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
            self.ask_law(Defined::Promised(call.of));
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
