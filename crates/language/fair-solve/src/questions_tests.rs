//! One question a design would ask of each theory, with its answer, and the
//! behaviours every answer rests on.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::Hash;
use std::num::NonZeroU32;

use crate::{
    Answer, Asks, BoolS, Computes, Data, Engine, Error, FnSym, IntS, Model, NotBuilt, Number, RatS,
    SeqS, SetS, Sort, Sorted, Stated, Sx, Term, TimeS, Unanswered, Unfolds, Unknown, Value,
};
use fair_base::OutOfRange;
use fair_lang_base::Rational;

use crate::build::Caller;
use crate::engine::tests::{FIRST, SEARCHES, Searched};
use crate::model::Owing;
use crate::store::sort::{AnySort, CharS, FinSort, SortForm, held};
use crate::store::term::Store;
use crate::theory::DEFAULT_BUDGET;

/// What a variable of these questions stands for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    State,
    Jobs,
    Held,
    Queued,
    Most,
    Owner(u8),
    Pool,
    Pools,
    Job(u8),
}

/// What ends a test: a refusal of what it built, or a halt of the solver.
#[derive(Debug)]
#[expect(dead_code, reason = "a failed test shows them through Debug")]
enum Failed {
    Refused(Error),
    Unanswered(Unanswered),
}

impl From<Error> for Failed {
    fn from(why: Error) -> Failed {
        Failed::Refused(why)
    }
}

impl From<Unanswered> for Failed {
    fn from(why: Unanswered) -> Failed {
        Failed::Unanswered(why)
    }
}

impl From<Unknown> for Failed {
    fn from(why: Unknown) -> Failed {
        Failed::Unanswered(Unanswered::Withheld(why))
    }
}

impl From<OutOfRange> for Failed {
    fn from(why: OutOfRange) -> Failed {
        Failed::Unanswered(Unanswered::from(why))
    }
}

impl From<NotBuilt> for Failed {
    fn from(why: NotBuilt) -> Failed {
        match why {
            NotBuilt::Refused(why) => Failed::Refused(why),
            NotBuilt::Withheld(why) => Failed::Unanswered(Unanswered::Withheld(why)),
        }
    }
}

type Tested = Result<(), Failed>;

/// The question of the truths, each made closed: whether `goal` holds
/// wherever `given` holds.
fn ask<'s, K: Clone + Eq + Hash>(
    e: &mut Engine<'s, K>,
    asks: &Asks<'s>,
    given: &[Sx<'s, BoolS>],
    goal: Sx<'s, BoolS>,
    computes: &mut dyn Computes<'s>,
) -> Result<Answer<Model<'s>>, Error> {
    let given = given
        .iter()
        .map(|truth| e.closed(*truth))
        .collect::<Result<Vec<_>, _>>()?;
    let goal = e.closed(goal)?;
    Ok(e.prove(asks, &given, goal, computes))
}

/// The sorts a test names by key, in every scope.
impl<'s> Engine<'s, Key> {
    /// The one finite sort with the key.
    fn finite_sort_of(&mut self, key: Key, size: NonZeroU32) -> Result<FinSort<'s>, Error> {
        let form = |sort: held::Sort| match sort.0 {
            SortForm::Fin(fin) if fin.size == size => Some(fin),
            SortForm::Fin(_)
            | SortForm::Bool
            | SortForm::Num(_)
            | SortForm::Any(_)
            | SortForm::Set(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_)
            | SortForm::Time => None,
        };
        let made = |store: &mut Store<Key>| FinSort::new(store.fresh_sort(), size);
        let fin = self.store.sort_named(key, form, made)?;
        Ok(FinSort::new(fin.id, fin.size))
    }

    /// The one opaque sort with the key.
    fn opaque_sort_of(&mut self, key: Key) -> Result<AnySort<'s>, Error> {
        let made = |store: &mut Store<Key>| AnySort::new(store.fresh_sort());
        let form = |sort: held::Sort| match sort.0 {
            SortForm::Any(any) => Some(any),
            SortForm::Bool
            | SortForm::Num(_)
            | SortForm::Fin(_)
            | SortForm::Set(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_)
            | SortForm::Time => None,
        };
        Ok(AnySort::new(self.store.sort_named(key, form, made)?.0))
    }
}

fn int(n: i128) -> Value {
    Value::Num(Rational::from(n))
}

/// The member of a set of ints, as an int.
fn an_int(member: Term<'_>) -> Result<Sx<'_, IntS>, Error> {
    Ok(member.narrow()?)
}

#[test]
fn a_state_among_three_values_under_a_guard() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let states = e.finite_sort(NonZeroU32::new(3).unwrap());
        let [idle, busy, done] = [0, 1, 2].map(|i| states.value(i).unwrap());
        let state = e.var(states, Key::State);
        let jobs = e.var(IntS, Key::Jobs);
        let one = e.int(1);
        let has_jobs = e.le(one, jobs)?;
        let is_busy = e.is(state, busy)?;
        let guard = e.implies(is_busy, has_jobs);

        // The state is one of the three, with no fact that says so.
        let each = [e.is(state, idle)?, is_busy, e.is(state, done)?];
        let some = e.or(&each);
        let answer = ask(e, &asks, &[guard], some, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // The guard covers busy only, so done with no jobs refutes this.
        let not_idle = e.not(each[0]);
        let goal = e.implies(not_idle, has_jobs);
        let Answer::Refuted(model) = ask(e, &asks, &[guard], goal, &mut ())? else {
            panic!("done with no jobs refutes it");
        };
        assert_eq!(e.read(&model, state)?, done.index());
        assert!(e.read(&model, jobs)? < Rational::from(1));
        Ok(())
    })
}

#[test]
fn two_opaque_values_equal_through_a_third() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let owners = e.opaque_sort();
        let [a, b, c] = [0, 1, 2].map(|i| e.var(owners, Key::Owner(i)));
        let family = e.family();
        let quota = e.function(family, &[Sort::from(owners)], IntS);
        let (of_a, of_b) = (e.apply(quota, &[a.into()])?, e.apply(quota, &[b.into()])?);
        let (a_c, c_b) = (e.same(a, c)?, e.same(c, b)?);
        let quotas = e.same(of_a, of_b)?;
        // Both of what is given are needed, and are named by their places.
        let unrelated = e.var(BoolS, Key::Held);
        let answer = ask(e, &asks, &[a_c, unrelated, c_b], quotas, &mut ())?;
        assert_eq!(answer, Answer::Proved(vec![0, 2]));

        // Without c = b the two owners may differ, and so may their quotas.
        let Answer::Refuted(model) = ask(e, &asks, &[a_c], quotas, &mut ())? else {
            panic!("a and b may differ");
        };
        assert_ne!(e.value(&model, a.into())?, e.value(&model, b.into())?);
        assert_ne!(e.read(&model, of_a)?, e.read(&model, of_b)?);
        Ok(())
    })
}

#[test]
fn a_bound_on_a_sum() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let [held, queued, most] = [Key::Held, Key::Queued, Key::Most].map(|k| e.var(IntS, k));
        let (zero, ten) = (e.int(0), e.int(10));
        let total = e.add(held, queued)?;
        let facts = [
            e.le(zero, held)?,
            e.le(zero, queued)?,
            e.le(total, most)?,
            e.le(most, ten)?,
        ];
        let within = e.le(held, ten)?;
        let answer = ask(e, &asks, &facts, within, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        let five = e.int(5);
        let tighter = e.le(held, five)?;
        let Answer::Refuted(model) = ask(e, &asks, &facts, tighter, &mut ())? else {
            panic!("held may be above 5");
        };
        let [held_at, queued_at, most_at] = [held, queued, most].map(|v| e.read(&model, v));
        let (held_at, queued_at) = (held_at?, queued_at?);
        assert!(held_at > Rational::from(5) && queued_at >= Rational::from(0));
        assert!(held_at.checked_add(queued_at)? <= most_at?);

        // Half of an odd number is a rational and no int.
        let half = e.scale(2, held)?;
        let seven = e.int(7);
        let odd = e.same(half, seven)?;
        let never = e.truth(false);
        let answer = ask(e, &asks, &[odd], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let ratio = e.var(RatS, Key::Held);
        let twice = e.scale(2, Number::Rat(ratio))?;
        let odd = e.same(twice, seven)?;
        let Answer::Refuted(model) = ask(e, &asks, &[odd], never, &mut ())? else {
            panic!("7/2 is a rational");
        };
        assert_eq!(e.read(&model, ratio)?, Rational::of(7, 2).unwrap());
        Ok(())
    })
}

#[test]
fn an_int_and_a_rational_meet_as_numbers() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (n, q) = (e.var(IntS, Key::Held), e.var(RatS, Key::Queued));
        let (n, q) = (Number::Int(n), Number::Rat(q));
        let sum = e.add(n, q)?;
        assert!(matches!(sum, Number::Rat(_)));
        let half = e.rat(Rational::of(1, 2).unwrap());
        let (one, two) = (e.int(1), e.int(2));
        let given = [e.same(n, one)?, e.same(q, half)?];
        let above = e.lt(Number::Int(one), sum)?;
        let below = e.lt(sum, Number::Int(two))?;
        let both = e.and(&[above, below]);
        let answer = ask(e, &asks, &given, both, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_choice_takes_the_case_its_condition_picks() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (pick, x) = (e.var(BoolS, Key::Held), e.var(IntS, Key::Most));
        let (one, two) = (e.int(1), e.int(2));
        let chosen = e.ite(pick, one, two)?;
        let given = [e.same(x, chosen)?, e.not(pick)];
        let goal = e.same(x, two)?;
        let answer = ask(e, &asks, &given, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let Answer::Refuted(model) = ask(e, &asks, &[given[0]], goal, &mut ())? else {
            panic!("the first case may be taken");
        };
        assert!(e.read(&model, pick)?);
        assert_eq!(e.read(&model, chosen)?, Rational::from(1));
        Ok(())
    })
}

#[test]
fn a_member_of_a_named_set() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let jobs = e.set_sort(Sort::INT);
        let pool = e.var(jobs, Key::Pool);
        let [first, second] = [0, 1].map(|i| e.var(IntS, Key::Job(i)));
        let one = e.int(1);
        let positive = Engine::every(e, pool, |e, job| Ok::<_, Failed>(e.le(one, an_int(job)?)?))?;
        let (in_first, in_second) = (
            e.member(first.into(), pool)?,
            e.member(second.into(), pool)?,
        );
        let facts = [positive, in_first];

        let goal = e.le(one, first)?;
        let answer = ask(e, &asks, &facts, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // Two members that differ make the size at least 2, and no more.
        let alike = e.same(first, second)?;
        let differ = e.not(alike);
        let size = e.size(pool);
        let (two, three) = (e.int(2), e.int(3));
        let at_least_two = e.le(two, size)?;
        let given = [positive, in_first, in_second, differ];
        let answer = ask(e, &asks, &given, at_least_two, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let at_least_three = e.le(three, size)?;
        let Answer::Refuted(model) = ask(e, &asks, &given, at_least_three, &mut ())? else {
            panic!("a pool of two refutes it");
        };
        let members = [
            e.value(&model, first.into())?,
            e.value(&model, second.into())?,
        ];
        assert_eq!(e.value(&model, pool.into())?, Value::Set(members.into()));
        assert_eq!(e.value(&model, size.into())?, int(2));

        // No member is below 1 where every member is at least 1.
        let none_below = Engine::every(e, pool, |e, job| {
            let below = e.lt(an_int(job)?, one)?;
            Ok::<_, Failed>(e.not(below))
        })?;
        let answer = ask(e, &asks, &facts, none_below, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn a_body_that_fails_gives_its_failure_and_leaves_the_engine_whole() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let jobs = e.set_sort(Sort::INT);
        let pool = e.var(jobs, Key::Pool);
        let failed = Engine::every(e, pool, |_, _| Err("the caller's own"));
        assert_eq!(failed, Err("the caller's own"));
        let job = e.var(IntS, Key::Job(0));
        let one = e.int(1);
        let positive = Engine::every(e, pool, |e, member| {
            Ok::<_, Failed>(e.le(one, an_int(member)?)?)
        })?;
        let inside = e.member(job.into(), pool)?;
        let goal = e.le(one, job)?;
        let answer = ask(e, &asks, &[positive, inside], goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_term_of_a_binder_read_outside_it_is_refused_where_made_closed() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let jobs = e.set_sort(Sort::INT);
        let (pool, others) = (e.var(jobs, Key::Pool), e.var(jobs, Key::Pools));
        let mut kept = None;
        let one = e.int(1);
        let held = Engine::every(e, pool, |e, member| {
            kept = Some(an_int(member)?);
            Ok::<_, Failed>(e.le(one, an_int(member)?)?)
        })?;
        let leaked = kept.unwrap();
        let reads = e.le(one, leaked)?;
        assert_eq!(e.closed(reads), Err(Error::UNBOUND));
        // A member of an inner binder read in the outer one leaves the outer
        // truth reading a variable no binder binds.
        let mut inner = None;
        let outer = Engine::every(e, pool, |e, _| {
            Engine::every(e, others, |e, deeper| {
                inner = Some(an_int(deeper)?);
                Ok::<_, Failed>(e.truth(true))
            })?;
            Ok::<_, Failed>(e.le(one, inner.unwrap())?)
        })?;
        assert_eq!(e.closed(outer), Err(Error::UNBOUND));
        let answer = ask(e, &asks, &[held], held, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn set_questions_that_once_had_no_answer() -> Tested {
    // A set of ints in a set of sets: members of two set sorts.
    Engine::<Key>::with(|e, asks| {
        let ints = e.set_sort(Sort::INT);
        let sets = e.set_sort(ints.sort());
        let (job, pool) = (e.var(IntS, Key::Job(0)), e.var(ints, Key::Pool));
        let pools = e.var(sets, Key::Pools);
        let given = [e.member(job.into(), pool)?, e.member(pool.into(), pools)?];
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("a job in a pool in the pools can hold");
        };
        let held = e.value(&model, pool.into())?;
        assert_eq!(e.value(&model, pools.into())?, Value::Set([held].into()));
        Tested::Ok(())
    })?;

    // A member term that reads the bound member names a new member each round.
    Engine::<Key>::with(|e, asks| {
        let ints = e.set_sort(Sort::INT);
        let (job, pool) = (e.var(IntS, Key::Job(0)), e.var(ints, Key::Pool));
        let no_doubles = Engine::every(e, pool, |e, member| {
            let twice = e.scale(2, an_int(member)?)?;
            let inside = e.member(twice.into(), pool)?;
            Ok::<_, Failed>(e.not(inside))
        })?;
        let doubles = e.not(no_doubles);
        let goal = e.member(job.into(), pool)?;
        let answer = ask(e, &asks, &[doubles], goal, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)));
        Ok(())
    })
}

#[test]
fn a_size_against_members_no_term_names() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let jobs = e.set_sort(Sort::INT);
        let (pool, pools) = (e.var(jobs, Key::Pool), e.var(jobs, Key::Pools));
        let (one, three) = (e.int(1), e.int(3));
        let positive = Engine::every(e, pool, |e, job| Ok::<_, Failed>(e.le(one, an_int(job)?)?))?;

        // A pool of four positive jobs refutes a size of at most 3.
        let size = e.size(pool);
        let small = e.le(size, three)?;
        let Answer::Refuted(model) = ask(e, &asks, &[positive], small, &mut ())? else {
            panic!("a pool of four refutes it");
        };
        let pooled = e.value(&model, pool.into())?;
        let Some(members) = pooled.as_set() else {
            panic!("a pool is a set");
        };
        assert!(members.len() > 3 && members.iter().all(|job| *job >= int(1)));
        assert_eq!(e.value(&model, size.into())?, int(members.len() as i128));

        // A pool within another is no larger.
        let within = Engine::every(e, pool, |e, job| e.member(job, pools))?;
        let other = e.size(pools);
        let no_larger = e.le(size, other)?;
        let answer = ask(e, &asks, &[positive, within], no_larger, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn a_question_no_theory_decides_is_unknown_and_stays_alone() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let [x, z] = [Key::Held, Key::Most].map(|k| e.var(IntS, k));
        // No int has the square 2, and each model found is ruled out alone.
        let square = e.mul(x, x)?;
        let (zero, two) = (e.int(0), e.int(2));
        let given = [e.same(square, two)?];
        let never = e.truth(false);
        let far = ask(e, &asks, &given, never, &mut ())?;
        assert_eq!(
            far,
            Answer::Unanswered(Unanswered::Withheld(Unknown::NONLINEAR))
        );

        // The next question on the same engine has its own answer.
        let (low, goal) = (e.le(z, zero)?, e.le(z, two)?);
        let answer = ask(e, &asks, &[low], goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn givens_that_only_a_stated_fact_shows_absurd_prove() -> Tested {
    // Each given holds before the search decides anything, and no theory
    // opposes the three until the collections state the body of the job.
    Engine::<Key>::with(|e, asks| {
        let jobs = e.set_sort(Sort::INT);
        let pool = e.var(jobs, Key::Pool);
        let job = e.var(IntS, Key::Job(0));
        let one = e.int(1);
        let positive = Engine::every(e, pool, |e, member| {
            Ok::<_, Failed>(e.le(one, an_int(member)?)?)
        })?;
        let (inside, below) = (e.member(job.into(), pool)?, e.lt(job, one)?);
        let (never, unrelated) = (e.truth(false), e.var(BoolS, Key::Held));
        let answer = ask(e, &asks, &[positive, inside], never, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)));
        let given = [positive, inside, unrelated, below];
        let answer = ask(e, &asks, &given, never, &mut ())?;
        assert_eq!(answer, Answer::Proved(vec![0, 1, 3]));
        Tested::Ok(())
    })?;

    // The same of a product: 2 times 3 is not 7.
    Engine::<Key>::with(|e, asks| {
        let [x, y] = [Key::Held, Key::Queued].map(|k| e.var(IntS, k));
        let (two, three, seven) = (e.int(2), e.int(3), e.int(7));
        let product = e.mul(x, y)?;
        let (is_seven, never) = (e.same(product, seven)?, e.truth(false));
        let given = [e.same(x, two)?, e.same(y, three)?, is_seven];
        let answer = ask(e, &asks, &given, never, &mut ())?;
        assert_eq!(answer, Answer::Proved(vec![0, 1, 2]));
        Ok(())
    })
}

#[test]
fn bounds_over_many_counters_and_ints_that_only_rationals_meet() -> Tested {
    Engine::<Key>::with(|e, asks| {
        // Forty counters, each at least one above the one before.
        let steps: Vec<_> = (0..40).map(|i| e.var(IntS, Key::Job(i))).collect();
        let one = e.int(1);
        let mut rises = Vec::new();
        for pair in steps.windows(2) {
            let next = e.add(pair[0], one)?;
            rises.push(e.le(next, pair[1])?);
        }
        let (first, last) = (steps[0], steps[39]);
        let (far, farther) = (e.int(39), e.int(40));
        let (reach, more) = (e.add(first, far)?, e.add(first, farther)?);
        let goal = e.le(reach, last)?;
        let answer = ask(e, &asks, &rises, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let goal = e.le(more, last)?;
        let Answer::Refuted(model) = ask(e, &asks, &rises, goal, &mut ())? else {
            panic!("the last may be 39 above the first");
        };
        let gap = e.read(&model, last)?.checked_sub(e.read(&model, first)?)?;
        assert_eq!(gap, Rational::from(39));

        // m = 3·k + 1 with 3·n = m or 3·n = m + 1: rationals meet it, no ints do.
        let [m, k, n] = [Key::Held, Key::Queued, Key::Most].map(|k| e.var(IntS, k));
        let (thrice_k, thrice_n) = (e.scale(3, k)?, e.scale(3, n)?);
        let (after, above) = (e.add(thrice_k, one)?, e.add(m, one)?);
        let given = [
            e.same(m, after)?,
            e.le(m, thrice_n)?,
            e.le(thrice_n, above)?,
        ];
        let never = e.truth(false);
        let answer = ask(e, &asks, &given, never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn a_model_gives_one_function_one_value_at_equal_arguments() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let rate = e.function(family, &[Sort::RAT], IntS);
        let [a, b] = [Key::Held, Key::Queued].map(|k| e.var(RatS, k));
        let most = e.var(IntS, Key::Most);
        let (at_a, at_b) = (e.apply(rate, &[a.into()])?, e.apply(rate, &[b.into()])?);
        // The goal folds to false, so the question never reads `rate(b)`.
        let (one, yes) = (e.int(1), e.truth(true));
        let given = [e.le(one, at_a)?, e.le(at_a, most)?];
        let (unread, never) = (e.same(at_b, one)?, e.truth(false));
        let folded = e.or(&[unread, yes]);
        assert_eq!(e.not(folded), never);
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("the facts can hold");
        };
        let same_place = e.value(&model, a.into())? == e.value(&model, b.into())?;
        let same_rate = e.read(&model, at_a)? == e.read(&model, at_b)?;
        assert!(!same_place || same_rate);
        assert!(e.read(&model, at_a)? >= Rational::from(1));
        Ok(())
    })
}

#[test]
fn two_records_whose_fields_agree_are_one() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let pools = e.opaque_sort();
        let (holding, presence) = (e.family(), e.family());
        let held = e.function(holding, &[Sort::from(pools)], Sort::INT);
        let present = e.function(presence, &[Sort::from(pools)], BoolS);
        // `held` counts only where the pool is present.
        let data = Data::Either {
            tag: present,
            variants: [Vec::new(), vec![held]],
        };
        e.data(pools, &data)?;
        // A sort is data of one declaration.
        let other = Data::Record(vec![held]);
        assert_eq!(e.data(pools, &other), Err(Error::REDECLARED));
        let [a, b] = [0, 1].map(|i| e.var(pools, Key::Owner(i)));
        let (a_in, b_in) = (
            e.apply(present, &[a.into()])?,
            e.apply(present, &[b.into()])?,
        );
        let (a_held, b_held) = (e.apply(held, &[a.into()])?, e.apply(held, &[b.into()])?);
        let same = e.same(a, b)?;
        // Both present with one count: one pool.
        let counts = e.same(a_held, b_held)?;
        let answer = ask(e, &asks, &[a_in, b_in, counts], same, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        // Both absent, whatever their counts: one pool.
        let given = [e.not(a_in), e.not(b_in)];
        let answer = ask(e, &asks, &given, same, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        // Present with two counts: two pools.
        let apart = e.not(counts);
        let answer = ask(e, &asks, &[a_in, b_in, apart], same, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)));

        // A pool made present with a count reads both, and none is it.
        let three = e.int(3);
        let made = e.make(pools, 1, &[three.into()])?;
        let made_held = e.apply(held, &[made.into()])?;
        let (never, reads) = (e.truth(false), e.same(made_held, three)?);
        let answer = ask(e, &asks, &[], reads, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let none = e.make(pools, 0, &[])?;
        let one = e.same(made, none)?;
        let answer = ask(e, &asks, &[one], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn a_set_with_a_record_unlike_every_other_is_unlike_the_set_without_it() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let pools = e.opaque_sort();
        let holding = e.family();
        let held = e.function(holding, &[Sort::from(pools)], Sort::INT);
        e.data(pools, &Data::Record(vec![held]))?;
        let sets = e.set_sort(Sort::from(pools));
        // `all` is `some`, which holds a pool of 1, and a pool of 2, which the
        // model compares first.
        let (one, two) = (e.int(1), e.int(2));
        let written = e.make(pools, 0, &[two.into()])?;
        let written = e.set_of(sets, &[written.into()])?;
        let a = e.var(pools, Key::Owner(0));
        let [some, all] = [1, 2].map(|i| e.var(sets, Key::Owner(i)));
        let both = e.union(some, written)?;
        let a_held = e.apply(held, &[a.into()])?;
        let given = [
            e.same(all, both)?,
            e.member(a.into(), some)?,
            e.member(a.into(), all)?,
            e.same(a_held, one)?,
        ];
        let never = e.truth(false);
        let answer = ask(e, &asks, &given, never, &mut ())?;
        let Answer::Refuted(model) = answer else {
            panic!("a model holds them all, and the answer is {answer:?}");
        };
        assert_eq!(e.read(&model, all)?.len(), 2);
        Ok(())
    })
}

#[test]
fn a_row_read_at_a_choice_between_records_takes_the_fields_read_after_it() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let pools = e.opaque_sort();
        let (holding, checking) = (e.family(), e.family());
        let held = e.function(holding, &[Sort::from(pools)], Sort::INT);
        let checked = e.function(checking, &[Sort::INT], BoolS);
        e.data(pools, &Data::Record(vec![held]))?;
        let [a, b] = [0, 1].map(|i| e.var(pools, Key::Owner(i)));
        // The row of `checked` is made before the fields that tell `a` and
        // `b` apart.
        let (one, two) = (e.int(1), e.int(2));
        let alike = e.same(a, b)?;
        let chosen = e.ite(alike, one, two)?;
        let at_chosen = e.apply(checked, &[chosen.into()])?;
        let (a_held, b_held) = (e.apply(held, &[a.into()])?, e.apply(held, &[b.into()])?);
        let counts = e.same(a_held, b_held)?;
        let given = [at_chosen, e.not(counts)];
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("two records with two counts may be checked at 2");
        };
        assert_eq!(e.read(&model, chosen)?, Rational::from(2));
        Ok(())
    })
}

#[test]
fn a_finite_term_takes_one_value_and_two_values_differ() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let two = e.finite_sort(NonZeroU32::new(2).unwrap());
        let [s, t, u] = [0, 1, 2].map(|i| e.var(two, Key::Owner(i)));
        let (first, second) = (two.value(0).unwrap(), two.value(1).unwrap());
        let never = e.truth(false);
        let both = [e.is(s, first)?, e.is(s, second)?];
        let answer = ask(e, &asks, &both, never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // Three values pairwise apart do not fit a sort of two.
        let pairs = [e.same(s, t)?, e.same(t, u)?, e.same(s, u)?];
        let given = pairs.map(|same| e.not(same));
        let answer = ask(e, &asks, &given, never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let Answer::Refuted(model) = ask(e, &asks, &given[..2], never, &mut ())? else {
            panic!("two apart fit a sort of two");
        };
        assert_ne!(e.read(&model, s)?, e.read(&model, t)?);

        // A named sort is not made again at another size, nor as opaque.
        let named = e.finite_sort_of(Key::State, NonZeroU32::new(3).unwrap())?;
        assert_eq!(
            e.finite_sort_of(Key::State, NonZeroU32::new(3).unwrap()),
            Ok(named)
        );
        let resized = e.finite_sort_of(Key::State, NonZeroU32::new(4).unwrap());
        assert_eq!(resized, Err(Error::KEY_TAKEN));
        assert_eq!(e.opaque_sort_of(Key::State), Err(Error::KEY_TAKEN));
        Ok(())
    })
}

#[test]
fn lists_by_length_and_place() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let ints = e.seq_sort(Sort::INT);
        let [a, b] = [Key::Pool, Key::Pools].map(|k| e.var(ints, k));
        let joined = e.join(a, b)?;
        let (la, lb, lj) = (e.length(a), e.length(b), e.length(joined));
        let sum = e.add(la, lb)?;
        let lengths = e.same(lj, sum)?;
        let answer = ask(e, &asks, &[], lengths, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // The joined list holds `b`'s first element at `a`'s length.
        let (zero, one) = (e.int(0), e.int(1));
        let has_some = e.le(one, lb)?;
        let (first_b, there) = (e.at(b, zero), e.at(joined, la));
        let same = e.same(there, first_b)?;
        let answer = ask(e, &asks, &[has_some], same, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // Its first part and its rest join to the list again.
        let n = e.var(IntS, Key::Held);
        let (head, rest) = (e.take(a, n), e.drop(a, n));
        let again = e.join(head, rest)?;
        let whole = e.same(again, a)?;
        let answer = ask(e, &asks, &[], whole, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // A member stands at a place, and the model shows it there.
        let x = e.var(IntS, Key::Job(0));
        let members = e.members(a);
        let inside = e.member(x.into(), members)?;
        let short = e.same(la, one)?;
        let at_first = e.at(a, zero);
        let is_first = e.same(at_first, x)?;
        let answer = ask(e, &asks, &[inside, short], is_first, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let seven = e.int(7);
        let is_seven = e.same(x, seven)?;
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &[inside, is_seven], never, &mut ())? else {
            panic!("a list may hold 7");
        };
        let listed = e.value(&model, a.into())?;
        let Some(elements) = listed.as_seq() else {
            panic!("a list is a sequence");
        };
        assert!(elements.contains(&int(7)));

        // An element replaced is there, and the length stays.
        let replaced = e.replace_at(a, zero, seven.into())?;
        let put = e.at(replaced, zero);
        let (is_put, kept) = (e.same(put, seven)?, e.length(replaced));
        let kept = e.same(kept, la)?;
        let both = e.and(&[is_put, kept]);
        let a_has_some = e.le(one, la)?;
        let answer = ask(e, &asks, &[a_has_some], both, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // The first place of an element is no later than a place it holds.
        let index = e.index(a, x.into())?;
        let early = e.le(index, zero)?;
        let answer = ask(e, &asks, &[is_first, short], early, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        Ok(())
    })
}

#[test]
fn texts_join_and_compare() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let texts = e.text_sort();
        let [x, y] = [Key::Pool, Key::Pools].map(|k| e.var(texts, k));
        let never = e.truth(false);

        // Two texts written are two values, and a join ends as its last part.
        let (ab, c, abc) = (e.text("ab"), e.text("c"), e.text("abc"));
        let differ = e.same(ab, c)?;
        assert_eq!(differ, never);
        let x_c = e.join(x, c)?;
        let (makes_abc, is_ab) = (e.same(x_c, abc)?, e.same(x, ab)?);
        let answer = ask(e, &asks, &[makes_abc], is_ab, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let starts = e.starts_with(abc, ab)?;
        let ends = e.ends_with(abc, c)?;
        let both = e.and(&[starts, ends]);
        let answer = ask(e, &asks, &[], both, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // Two parts of "ab" that are not empty are "a" and "b".
        let empty = e.text("");
        let (x_empty, y_empty) = (e.same(x, empty)?, e.same(y, empty)?);
        let xy = e.join(x, y)?;
        let parts = [e.not(x_empty), e.not(y_empty), e.same(xy, ab)?];
        let Answer::Refuted(model) = ask(e, &asks, &parts, never, &mut ())? else {
            panic!("\"a\" and \"b\" make \"ab\"");
        };
        let (read_x, read_y) = (e.value(&model, x.into())?, e.value(&model, y.into())?);
        assert_eq!(
            (read_x.as_text(), read_y.as_text()),
            (Some("a".into()), Some("b".into()))
        );

        // A text that holds "b" is no text without it.
        let b = e.text("b");
        let holds = e.contains(x, b)?;
        let is_c = e.same(x, c)?;
        let answer = ask(e, &asks, &[holds, is_c], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn sets_made_of_others() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let ints = e.set_sort(Sort::INT);
        let [a, b] = [Key::Pool, Key::Pools].map(|k| e.var(ints, k));
        let x = e.var(IntS, Key::Job(0));
        let either = e.union(a, b)?;
        let (in_either, in_a, in_b) = (
            e.member(x.into(), either)?,
            e.member(x.into(), a)?,
            e.member(x.into(), b)?,
        );
        let not_a = e.not(in_a);
        let answer = ask(e, &asks, &[in_either, not_a], in_b, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let both = e.inter(a, b)?;
        let in_both = e.member(x.into(), both)?;
        let answer = ask(e, &asks, &[in_both], in_a, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));

        // A range holds the ints between its ends, and a set written its
        // members.
        let (one, three) = (e.int(1), e.int(3));
        let range = e.range(one, three);
        let (in_range, below) = (e.member(x.into(), range)?, e.le(x, three)?);
        let answer = ask(e, &asks, &[in_range], below, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let written = e.set_of(ints, &[one.into(), three.into()])?;
        let in_written = e.member(x.into(), written)?;
        let (is_one, is_three) = (e.same(x, one)?, e.same(x, three)?);
        let either = e.or(&[is_one, is_three]);
        let answer = ask(e, &asks, &[in_written], either, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let Answer::Refuted(model) = ask(e, &asks, &[in_either], in_a, &mut ())? else {
            panic!("a member of `b` alone refutes it");
        };
        let made = e.value(&model, b.into())?;
        let Some(of_b) = made.as_set() else {
            panic!("a set is a set");
        };
        assert!(of_b.contains(&e.value(&model, x.into())?));
        Ok(())
    })
}

#[test]
fn maps_by_keys_and_values() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let to_ints = e.map_sort(Sort::INT, Sort::INT);
        let [m, n] = [Key::Pool, Key::Pools].map(|k| e.var(to_ints, k));
        let k = e.var(IntS, Key::Job(0));
        let (at_m, at_n) = (e.get(m, k.into())?, e.get(n, k.into())?);
        let (one, same) = (e.same(m, n)?, e.same(at_m, at_n)?);
        let answer = ask(e, &asks, &[one], same, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");

        // The empty map has no key, and a map with a key holds it.
        let none = e.empty_map(to_ints);
        let keys = e.keys(none);
        let (inside, never) = (e.member(k.into(), keys)?, e.truth(false));
        let answer = ask(e, &asks, &[inside], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)));
        let five = e.int(5);
        let keys = e.keys(m);
        let given = [e.member(k.into(), keys)?, e.same(at_m, five)?];
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("a map may hold 5 under a key");
        };
        let mapped = e.value(&model, m.into())?;
        let Value::Map(held) = mapped else {
            panic!("a map is a map");
        };
        assert_eq!(held.get(&e.value(&model, k.into())?), Some(&int(5)));
        Ok(())
    })
}

#[test]
fn a_set_of_maps_holds_each_member_with_the_keys_it_has() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let to_ints = e.map_sort(Sort::INT, Sort::INT);
        // The sort of the sets of maps is made before the sort of the keys.
        let maps = e.set_sort(to_ints.sort());
        let (pool, m) = (e.var(maps, Key::Pools), e.var(to_ints, Key::Pool));
        let k = e.var(IntS, Key::Job(0));
        let keys = e.keys(m);
        let given = [e.member(m.into(), pool)?, e.member(k.into(), keys)?];
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("a set may hold a map with a key");
        };
        let Value::Set(held) = e.value(&model, pool.into())? else {
            panic!("a set is a set");
        };
        assert!(held.contains(&e.value(&model, m.into())?));
        Ok(())
    })
}

#[test]
fn a_law_over_an_optional_of_any_sort_holds_at_each_sort() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let param = e.opaque_sort();
        let (presence, holding, picking) = (e.family(), e.family(), e.family());
        let optionals = e.data_family(Key::Pools, &[param])?;
        let present = e.function(presence, &[Sort::from(optionals)], BoolS);
        let held = e.function(holding, &[Sort::from(optionals)], Sort::from(param));
        let data = Data::Either {
            tag: present,
            variants: [Vec::new(), vec![held]],
        };
        e.data(optionals, &data)?;
        // What `pick` gives of an optional that holds a value is that value.
        let pick = e.function(picking, &[Sort::from(optionals)], param);
        let (law, ()) = Engine::law(
            e,
            &[param],
            Unfolds::Every,
            &[Sort::from(param)],
            |e, vars| {
                let x = vars[0];
                let some = e.make(optionals, 1, &[x])?;
                let picked = e.apply(pick, &[some.into()])?;
                let holds = e.same(picked, x)?;
                let triggers = vec![vec![picked.into()]];
                Ok::<_, Failed>((Stated { holds, triggers }, ()))
            },
        )?;
        let ints = e.data_at(optionals, &[Sort::INT])?;
        assert_eq!(e.data_at(optionals, &[Sort::INT])?, ints);
        let three = e.int(3);
        let some = e.make(ints, 1, &[three.into()])?;
        let pick_int = e.function(picking, &[Sort::from(ints)], IntS);
        let picked = e.apply(pick_int, &[some.into()])?;
        let goal = e.same(picked, three)?;
        let answer = ask(e, &asks, &[law], goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_chain_of_waits_keeps_within_its_bound() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let [start, mid, end] = [Key::Job(0), Key::Job(1), Key::Job(2)].map(|k| e.var(TimeS, k));
        // The first wait is at most 3 units and the second at most 4.
        let waits = [e.within(start, mid, 3)?, e.within(mid, end, 4)?];
        let seven = e.within(start, end, 7)?;
        let answer = ask(e, &asks, &waits, seven, &mut ())?;
        assert_eq!(answer, Answer::Proved(vec![0, 1]));

        let six = e.within(start, end, 6)?;
        let Answer::Refuted(model) = ask(e, &asks, &waits, six, &mut ())? else {
            panic!("the waits may sum to 7");
        };
        let [at_start, at_mid, at_end] = [start, mid, end].map(|t| e.read(&model, t));
        let (at_start, at_mid, at_end) = (at_start?, at_mid?, at_end?);
        assert!(at_mid.checked_sub(at_start)? <= Rational::from(3));
        assert!(at_end.checked_sub(at_mid)? <= Rational::from(4));
        assert!(at_end.checked_sub(at_start)? > Rational::from(6));
        Ok(())
    })
}

#[test]
fn a_fractional_bound_is_scaled_to_whole_units_by_the_engine() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let ratio = |n, d| Rational::of(n, d).map_err(|_| OutOfRange);
        let (half, third, under) = (ratio(1, 2)?, ratio(1, 3)?, ratio(4, 5)?);
        let sum = half.checked_add(third)?;
        let unit = crate::TimeUnit::fitting([half, third, sum, under])?;
        let [start, mid, end] = [Key::Job(0), Key::Job(1), Key::Job(2)].map(|k| e.var(TimeS, k));
        let waits = [
            e.within_in(unit, (start, mid), half)?,
            e.within_in(unit, (mid, end), third)?,
        ];
        let at_most_sum = e.within_in(unit, (start, end), sum)?;
        let answer = ask(e, &asks, &waits, at_most_sum, &mut ())?;
        assert_eq!(answer, Answer::Proved(vec![0, 1]));

        let too_soon = e.within_in(unit, (start, end), under)?;
        let answer = ask(e, &asks, &waits, too_soon, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_bound_the_unit_does_not_fit_is_out_of_range() -> Tested {
    Engine::<Key>::with(|e, _| {
        let unit = crate::TimeUnit::fitting([Rational::from(2)])?;
        let third = Rational::of(1, 3).map_err(|_| OutOfRange)?;
        let [a, b] = [Key::Job(0), Key::Job(1)].map(|k| e.var(TimeS, k));
        assert!(e.within_in(unit, (a, b), third).is_err());
        Ok(())
    })
}

#[test]
fn two_points_each_waiting_on_the_other_are_a_cycle_that_cannot_be_met() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let [a, b, c] = [Key::Job(0), Key::Job(1), Key::Job(2)].map(|k| e.var(TimeS, k));
        // Each comes at least one unit after the other.
        let given = [e.within(a, b, -1)?, e.within(b, a, -1)?, e.within(a, c, 5)?];
        let never = e.truth(false);
        let answer = ask(e, &asks, &given, never, &mut ())?;
        // The proof names the two gaps of the cycle and not the third.
        assert_eq!(answer, Answer::Proved(vec![0, 1]));
        Ok(())
    })
}

/// Two tasks of 3 units each, started from `zero` and finished by `end`,
/// one after the other in either order.
fn two_tasks_in<'s>(
    e: &mut Engine<'s, Key>,
    [zero, x, y]: [Sx<'s, TimeS>; 3],
    end: i128,
) -> Result<Vec<Sx<'s, BoolS>>, Failed> {
    let mut given = Vec::new();
    for start in [x, y] {
        given.push(e.within(zero, start, end - 3)?);
        given.push(e.within(start, zero, 0)?);
    }
    let (x_first, y_first) = (e.within(y, x, -3)?, e.within(x, y, -3)?);
    given.push(e.or(&[x_first, y_first]));
    Ok(given)
}

#[test]
fn two_tasks_on_one_resource_go_before_or_after_each_other() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let [zero, x, y] = [Key::Pool, Key::Job(0), Key::Job(1)].map(|k| e.var(TimeS, k));
        let never = e.truth(false);
        let roomy = two_tasks_in(e, [zero, x, y], 6)?;
        let Answer::Refuted(model) = ask(e, &asks, &roomy, never, &mut ())? else {
            panic!("both fit in 6 units, one after the other");
        };
        let (at_x, at_y) = (e.read(&model, x)?, e.read(&model, y)?);
        let apart = at_x.checked_sub(at_y)?;
        assert!(apart >= Rational::from(3) || apart <= Rational::from(-3));

        let tight = two_tasks_in(e, [zero, x, y], 5)?;
        let answer = ask(e, &asks, &tight, never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn equal_time_points_give_a_function_one_result() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let when = e.function(family, &[Sort::TIME], IntS);
        let [a, b] = [Key::Job(0), Key::Job(1)].map(|k| e.var(TimeS, k));
        let (at_a, at_b) = (e.apply(when, &[a.into()])?, e.apply(when, &[b.into()])?);
        let (one, never) = (e.int(1), e.truth(false));
        let given = [e.same(a, b)?, e.le(one, at_a)?];
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("the facts can hold");
        };
        assert_eq!(e.read(&model, a)?, e.read(&model, b)?);
        assert_eq!(e.read(&model, at_a)?, e.read(&model, at_b)?);
        Ok(())
    })
}

#[test]
fn a_diagram_of_time_points_states_the_gaps_between_their_values() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let [a, b, c] = [Key::Job(0), Key::Job(1), Key::Job(2)].map(|k| e.var(TimeS, k));
        let (first, second, never) = (e.within(a, b, 4)?, e.within(b, c, 3)?, e.truth(false));
        let Answer::Refuted(model) = ask(e, &asks, &[first, second], never, &mut ())? else {
            panic!("the gaps can be met");
        };
        let at = e.read(&model, a)?;
        let to_b = e.read(&model, b)?.checked_sub(at)?;
        let to_c = e.read(&model, c)?.checked_sub(at)?;
        let diagram = e.diagram(&model, &[a.into(), b.into(), c.into()])?;
        let [to_b, to_c] = [to_b, to_c].map(|d| d.as_int().expect("whole units"));
        let facts = vec![
            e.within(a, b, to_b)?,
            e.within(b, a, -to_b)?,
            e.within(a, c, to_c)?,
            e.within(c, a, -to_c)?,
        ];
        assert_eq!(diagram.facts, facts);
        assert!(diagram.numbers);
        Ok(())
    })
}

/// No term is a member of the set or a key of the map, so only what the facts say
/// of the set and the map themselves tells how many each has.
#[test]
fn a_diagram_says_what_a_set_and_a_map_of_opaque_values_hold() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let mark = Sort::from(e.opaque_sort());
        let (marks, held) = (e.set_sort(mark), e.map_sort(mark, mark));
        let (a, pool, map) = (
            e.var(mark, Key::Job(0)),
            e.var(marks, Key::Pool),
            e.var(held, Key::Held),
        );
        let keys = e.keys(map);
        let (two, never) = (e.int(2), e.truth(false));
        let (of_pool, of_map) = (e.size(pool), e.size(keys));
        let given = [
            e.same(of_pool, two)?,
            e.same(of_map, two)?,
            e.member(a, pool)?,
        ];
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("a set and a map can hold two");
        };
        let facts = e.diagram(&model, &[pool.into(), a, map.into()])?.facts;
        for fact in &facts {
            assert!(e.closed(*fact).is_ok(), "{fact:?}");
        }
        for goal in given {
            let answer = ask(e, &asks, &facts, goal, &mut ())?;
            assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        }
        let answer = ask(e, &asks, &facts, never, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_time_point_no_gap_reads_still_has_a_value() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let when = e.function(family, &[Sort::TIME], IntS);
        let a = e.var(TimeS, Key::Job(0));
        let at_a = e.apply(when, &[a.into()])?;
        let (one, never) = (e.int(1), e.truth(false));
        let given = [e.le(one, at_a)?];
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("the fact can hold");
        };
        assert!(e.read(&model, a).is_ok());
        Ok(())
    })
}

#[test]
fn a_law_over_a_time_point_holds_of_the_point_it_is_stated_at() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let when = e.function(family, &[Sort::TIME], IntS);
        let [base, b] = [Key::Job(0), Key::Job(1)].map(|k| e.var(TimeS, k));
        // Every point that `when` reads is at most 2 after the base.
        let (law, ()) = Engine::law(e, &[], Unfolds::Every, &[Sort::TIME], |e, vars| {
            let t = vars[0].narrow::<Sx<'_, TimeS>>().expect("a time point");
            let holds = e.within(base, t, 2)?;
            let triggers = vec![vec![e.apply(when, &[t.into()])?.into()]];
            Ok::<_, Failed>((Stated { holds, triggers }, ()))
        })?;
        let at_b = e.apply(when, &[b.into()])?;
        let zero = e.int(0);
        let given = [law, e.le(zero, at_b)?];
        let goal = e.within(base, b, 2)?;
        let answer = ask(e, &asks, &given, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let wrong = e.within(base, b, 1)?;
        let answer = ask(e, &asks, &given, wrong, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

/// Each instance makes the call the next one matches, so some are always past the bound.
#[test]
fn what_a_law_past_its_bound_leaves_open_is_still_ruled_out_by_the_rest() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let text = e.text_sort();
        let f = e.function(family, &[Sort::INT], text.sort());
        let (law, ()) = Engine::law(e, &[], Unfolds::Every, &[Sort::INT], |e, vars| {
            let n = vars[0].narrow::<Sx<'_, IntS>>().expect("an int");
            let one = e.int(1);
            let next = e.add(n, one)?;
            let (own, then) = (e.apply(f, &[n.into()])?, e.apply(f, &[next.into()])?);
            let holds = e.same(own, then)?;
            Ok::<_, Failed>((
                Stated {
                    holds,
                    triggers: vec![vec![own]],
                },
                (),
            ))
        })?;
        let (k, zero) = (e.var(IntS, Key::Most), e.int(0));
        let (at_k, at_zero) = (e.apply(f, &[k.into()])?, e.apply(f, &[zero.into()])?);
        let [a, b] = ["a", "b"].map(|written| Term::from(e.text(written)));
        let (is_a, above) = (e.same(at_zero, a)?, e.le(zero, k)?);
        let (is_b, is_zero) = (e.same(at_k, b)?, e.le(k, zero)?);
        let never = e.truth(false);
        let answer = ask(e, &asks, &[law, is_a, above, is_b, is_zero], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let answer = ask(e, &asks, &[law, is_a, above, is_b], never, &mut ())?;
        assert!(
            matches!(answer, Answer::Unanswered(why) if why.withheld_by_laws()),
            "{answer:?}"
        );
        Ok(())
    })
}

/// The condition of the instance is of no term the goal reads, so a model
/// that leaves it open keeps no fact of the law.
#[test]
fn a_model_keeps_each_instance_of_a_law_whose_condition_the_goal_does_not_read() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let ints = e.set_sort(Sort::INT);
        let f = e.function(family, &[ints.sort()], IntS);
        let zero = e.int(0);
        // What `f` gives of a set of members of at least 0 is at least 0.
        let (law, ()) = Engine::law(e, &[], Unfolds::Kept, &[ints.sort()], |e, vars| {
            let set = vars[0].narrow::<Sx<'_, SetS>>().expect("a set");
            let each = Engine::every(e, set, |e, member| {
                let member = member.narrow::<Sx<'_, IntS>>().expect("an int");
                Ok::<_, Failed>(e.le(zero, member)?)
            })?;
            let given = e.apply(f, &[set.into()])?;
            let conclusion = e.le(zero, given)?;
            let holds = e.implies(each, conclusion);
            let triggers = vec![vec![given.into()]];
            Ok::<_, Failed>((Stated { holds, triggers }, ()))
        })?;
        for (member, kept) in [(1, true), (-1, false)] {
            let member = e.int(member);
            let set = e.set_of(ints, &[member.into()])?;
            let given = e.apply(f, &[set.into()])?;
            let goal = e.le(zero, given)?;
            let answer = ask(e, &asks, &[law], goal, &mut ())?;
            assert_eq!(matches!(answer, Answer::Proved(_)), kept, "{answer:?}");
            assert_eq!(matches!(answer, Answer::Refuted(_)), !kept, "{answer:?}");
        }
        Ok(())
    })
}

/// A value of a sum one with a value made at an arm reads that arm's
/// value, though the two views of the arm's int are tied lazily.
#[test]
fn a_sum_made_at_an_arm_reads_its_value_there() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (texts, ints) = (e.opaque_sort(), e.opaque_sort());
        let (which_f, first_f, second_f) = (e.family(), e.family(), e.family());
        let sums = e.data_family(Key::Pools, &[texts, ints])?;
        let arms = e.finite_sort(NonZeroU32::new(2).unwrap());
        let which = e.function(which_f, &[Sort::from(sums)], arms);
        let first = e.function(first_f, &[Sort::from(sums)], Sort::from(texts));
        let second = e.function(second_f, &[Sort::from(sums)], Sort::from(ints));
        let data = Data::Tagged {
            tag: which,
            variants: vec![vec![first], vec![second]],
        };
        e.data(sums, &data)?;
        let text = e.text_sort();
        let inst = e.data_at(sums, &[text.sort(), Sort::INT])?;
        let tag = e.var(inst, Key::Held);
        let k = e.var(IntS, Key::Most);
        let made = e.make(inst, 1, &[k.into()])?;
        let given = e.same(made, tag)?;
        let second_at = e.function(second_f, &[Sort::from(inst)], IntS);
        let there = e.apply(second_at, &[tag.into()])?;
        let goal = e.same(there, k)?;
        let answer = ask(e, &asks, &[given], goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

/// Doubles an int.
struct Doubles;

impl Computes<'_> for Doubles {
    fn compute(&mut self, _: FnSym<'_>, args: &[Value]) -> Option<Value> {
        let n = args
            .first()
            .and_then(Value::as_num)
            .filter(|_| args.len() == 1)?;
        Some(Value::Num(n.checked_mul(Rational::from(2)).ok()?))
    }
}

#[test]
fn a_computed_function_holds_the_value_computed_at_its_arguments() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let double = e.function(family, &[Sort::INT], Sort::INT);
        e.computed(double);
        let x = e.var(IntS, Key::Held);
        let doubled = an_int(e.apply(double, &[x.into()])?)?;
        let (three, six) = (e.int(3), e.int(6));
        let (given, goal) = (e.same(x, three)?, e.same(doubled, six)?);
        // Read by its table alone, the double of 3 may be any int.
        let answer = ask(e, &asks, &[given], goal, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)));
        let answer = ask(e, &asks, &[given], goal, &mut Doubles)?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        // No int doubles to 7: each model's row is corrected until the bound.
        let seven = e.int(7);
        let (odd, never) = (e.same(doubled, seven)?, e.truth(false));
        match ask(e, &asks, &[odd], never, &mut Doubles)? {
            Answer::Unanswered(Unanswered::Withheld(why)) => {
                assert!(why.was_unsettled(&double));
            }
            other => panic!("an odd double is never met: {other:?}"),
        }
        Ok(())
    })
}

/// Adds up a list of ints.
struct Totals;

impl Computes<'_> for Totals {
    fn compute(&mut self, _: FnSym<'_>, args: &[Value]) -> Option<Value> {
        let [Value::Seq(items)] = args else {
            return None;
        };
        let zero = Rational::from(0);
        let sum = |sum: Rational, one: &Value| sum.checked_add(one.as_num()?).ok();
        items.iter().try_fold(zero, sum).map(Value::Num)
    }
}

/// The law's trigger is a list written with one element, which the list the
/// goal reads is only by its length.
#[test]
fn a_law_tells_a_call_with_a_wrong_value_by_the_values_of_its_arguments() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let ints = e.seq_sort(Sort::INT);
        let total = e.function(family, &[ints.sort()], Sort::INT);
        e.computed(total);
        let (law, ()) = Engine::law(e, &[], Unfolds::Every, &[Sort::INT], |e, vars| {
            let alone = e.list(ints, &[vars[0]])?;
            let call = e.apply(total, &[alone.into()])?;
            let holds = e.same(call, vars[0])?;
            let triggers = vec![vec![call]];
            Ok::<_, Failed>((Stated { holds, triggers }, ()))
        })?;
        let all = e.var(ints, Key::Jobs);
        let (zero, one) = (e.int(0), e.int(1));
        let length = e.length(all);
        let given = [law, e.same(length, one)?];
        let (called, first) = (e.apply(total, &[all.into()])?, e.at(all, zero));
        let goal = e.same(called, first)?;
        let answer = ask(e, &asks, &given, goal, &mut Totals)?;
        assert!(matches!(answer, Answer::Unanswered(_)), "{answer:?}");
        e.tell_by_statements();
        let answer = ask(e, &asks, &given, goal, &mut Totals)?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

/// `c ++ ab` and `ca ++ b` are both `c ++ a ++ b`, joined in two orders, and what is
/// cut from a list known to be one of them is known too.
#[test]
fn lists_joined_of_known_lists_are_one_whatever_the_order() -> Tested {
    /// Little enough that no two lists are compared by the places of their elements.
    const WORK: u64 = 1_000;
    Engine::<Key>::with(|e, asks| {
        let ints = e.seq_sort(Sort::INT);
        let [a, b] = [0, 1].map(|n| e.var(ints, Key::Job(n)));
        let [ab, ca, all] = [2, 3, 4].map(|n| e.var(ints, Key::Job(n)));
        let first = e.var(Sort::INT, Key::Job(5));
        let c = e.list(ints, &[first])?;
        let (is_ab, is_ca, one) = (e.join(a, b)?, e.join(c, a)?, e.join(c, ab)?);
        let given = [e.same(ab, is_ab)?, e.same(ca, is_ca)?, e.same(all, one)?];
        let count = e.int(1);
        let (other, rest) = (e.join(ca, b)?, e.drop(all, count));
        let (order, cut) = (e.same(one, other)?, e.same(rest, ab)?);
        let given = given.map(|holds| e.closed(holds)).into_iter();
        let given = given.collect::<Result<Vec<_>, _>>()?;
        let goals = [e.closed(order)?, e.closed(cut)?];
        let (answer, _) = e.prove_budget(&asks, &given, goals[0], &mut (), WORK);
        assert!(matches!(answer, Answer::Unanswered(_)), "{answer:?}");
        e.read_lists_as_known();
        for goal in goals {
            let (answer, _) = e.prove_budget(&asks, &given, goal, &mut (), WORK);
            assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        }
        Ok(())
    })
}

#[test]
fn each_element_of_a_joined_list_alone_is_that_of_its_parts() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let ints = e.seq_sort(Sort::INT);
        let [a, b] = [0, 1].map(|n| e.var(ints, Key::Job(n)));
        let joined = e.join(a, b)?;
        let whole = e.singly(joined);
        let [a, b] = [a, b].map(|part| e.singly(part));
        let (parts, turned) = (e.join(a, b)?, e.join(b, a)?);
        let (goal, other) = (e.same(whole, parts)?, e.same(whole, turned)?);
        assert!(matches!(
            ask(e, &asks, &[], goal, &mut ())?,
            Answer::Proved(_)
        ));
        assert!(matches!(
            ask(e, &asks, &[], other, &mut ())?,
            Answer::Refuted(_)
        ));
        Ok(())
    })
}

/// What is said of every two values of a type, of those that something else is said of,
/// is told of the values the goal's call has, and of no two where that does not hold.
#[test]
fn a_statement_over_a_type_is_told_of_the_values_its_calls_have() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let int_sets = e.set_sort(Sort::INT);
        let of_type = e.var(int_sets, Key::Jobs);
        let yes = e.truth(true);
        let (of_type, of, ()) =
            Engine::sort_universe(e, of_type, |_, _| Ok::<_, Failed>(([yes, yes], ())))?;
        let families = [e.family(), e.family()];
        let first = e.function(families[0], &[Sort::INT, Sort::INT], Sort::INT);
        let meets = e.function(families[1], &[Sort::INT], Sort::BOOL);
        let says = Engine::every(e, of_type, |e, x| {
            let inner = Engine::every(e, of_type, |e, y| {
                let call = e.apply(first, &[x, y])?;
                Ok::<_, Failed>(e.same(call, x)?)
            })?;
            let met: Sx<'_, BoolS> = e.apply(meets, &[x])?.narrow().map_err(Error::from)?;
            Ok::<_, Failed>(e.implies(met, inner))
        })?;
        let [a, b] = [0, 1].map(|n| e.var(Sort::INT, Key::Job(n)));
        let met: Sx<'_, BoolS> = e.apply(meets, &[a])?.narrow().map_err(Error::from)?;
        let call = e.apply(first, &[a, b])?;
        let goal = e.same(call, a)?;
        e.fit_statements();
        let given = [of[0], of[1], says, met];
        let answer = ask(e, &asks, &given, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let answer = ask(e, &asks, &given[..3], goal, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

/// Adds one to an int.
struct AddsOne;

impl Computes<'_> for AddsOne {
    fn compute(&mut self, _: FnSym<'_>, args: &[Value]) -> Option<Value> {
        let n = args
            .first()
            .and_then(Value::as_num)
            .filter(|_| args.len() == 1)?;
        Some(Value::Num(n.checked_add(Rational::from(1)).ok()?))
    }
}

#[test]
fn a_held_definition_enters_a_question_only_where_its_goal_rests_on_it() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let family = e.family();
        let next = e.function(family, &[Sort::INT], Sort::INT);
        let x = e.var(IntS, Key::Held);
        let applied = e.apply(next, &[x.into()])?;
        let one = e.int(1);
        let body = e.add(x, one)?;
        let defines = e.same(applied, body)?;
        let defines = e.closed(defines)?;
        e.held(applied, defines)?;
        let zero = e.int(0);
        let counted = e.le(zero, x)?;
        let ready = e.var(BoolS, Key::State);
        let picked = e.ite(ready, zero, an_int(applied)?)?;
        let y = e.var(IntS, Key::Most);
        let is_picked = e.same(y, picked)?;
        // A model whose terms read the call only in a case it does not take.
        let gives_one = e.same(y, one)?;
        let answer = ask(
            e,
            &asks,
            &[counted, ready, is_picked],
            gives_one,
            &mut AddsOne,
        )?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        assert_eq!(e.store.entered, 0, "no question entered the definition");
        // A goal that rests on the call's value at every argument.
        let positive = e.lt(zero, an_int(applied)?)?;
        let answer = ask(e, &asks, &[counted], positive, &mut AddsOne)?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        assert_eq!(
            e.store.entered, 1,
            "the question entered the definition once"
        );
        Ok(())
    })
}

fn path_parent<'s>(e: &mut Engine<'s, Key>, p: Sx<'s, SeqS>) -> Result<Sx<'s, SeqS>, Failed> {
    let slash = e.char('/');
    let zero = e.int(0);
    let trimmed = e.trim_end(p, slash)?;
    let last = e.last_index(trimmed, slash)?;
    let none_found = e.lt(last, zero)?;
    let at_root = e.same(last, zero)?;
    let empty = e.text("");
    let root = e.text("/");
    let prefix = e.take(p, last);
    let found = e.ite(at_root, Term::from(root), Term::from(prefix))?;
    let out = e.ite(none_found, Term::from(empty), found)?;
    Ok(out.narrow::<Sx<'s, SeqS>>().expect("a sequence"))
}

#[test]
fn trim_end_and_last_index_decide_forward_and_inversion() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let text = e.text_sort();
        // Forward: trailing slashes are stripped before taking the prefix.
        let sample = e.text("/a/b///");
        let got = path_parent(e, sample)?;
        let want = e.text("/a");
        let goal = e.same(got, want)?;
        assert!(matches!(
            ask(e, &asks, &[], goal, &mut ())?,
            Answer::Proved(_)
        ));

        // Inversion: two distinct paths can share parent "~/.local/bin".
        let dir = e.text("~/.local/bin");
        let [p1, p2] = [Key::Job(0), Key::Job(1)].map(|k| e.var(text, k));
        let par1 = path_parent(e, p1)?;
        let par2 = path_parent(e, p2)?;
        let eq1 = e.same(par1, dir)?;
        let eq2 = e.same(par2, dir)?;
        let same = e.same(p1, p2)?;
        let diff = e.not(same);
        let never = e.truth(false);
        // No fact says a trim_end's elements are its operand's prefix, so the question is searched again owing every term.
        let answer = ask(e, &asks, &[eq1, eq2, diff], never, &mut ())?;
        let Answer::Refuted(model) = answer else {
            panic!("two distinct paths under ~/.local/bin exist: {answer:?}");
        };
        assert_ne!(e.read(&model, p1)?, e.read(&model, p2)?);
        Ok(())
    })
}

#[test]
fn constructed_data_rejects_merged_distinct_text_fields() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let text = e.text_sort();
        let opt = e.opaque_sort();
        let (tag_f, val_f) = (e.family(), e.family());
        let tags = e.finite_sort(NonZeroU32::new(2).unwrap());
        let tag = e.function(tag_f, &[Sort::from(opt)], tags);
        let val = e.function(val_f, &[Sort::from(opt)], text.sort());
        let data = Data::Tagged {
            tag,
            variants: vec![vec![], vec![val]],
        };
        e.data(opt, &data)?;

        let a = e.text("1");
        let b = e.text("http://127.0.0.1:43187/v1/logs");
        let some_a = e.make(opt, 1, &[a.into()])?;
        let some_b = e.make(opt, 1, &[b.into()])?;
        let merged = e.same(some_a, some_b)?;
        let never = e.truth(false);
        let answer = ask(e, &asks, &[merged], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn what_is_asked_of_a_text_written_out_is_computed() -> Tested {
    Engine::<Key>::with(|e, _| {
        let (yes, no) = (e.truth(true), e.truth(false));
        let (letters, slash, part) = (e.text("abcab"), e.text("/"), e.text("ca"));
        assert_eq!(e.contains(letters, slash)?, no);
        assert_eq!(e.contains(letters, part)?, yes);
        assert_eq!(e.contains(part, letters)?, no);

        let [a, mark] = ['a', '/'].map(|c| e.char(c));
        let [first, last, none] = [0, 3, -1].map(|n| e.int(n));
        assert_eq!(e.index(letters, a)?, first);
        assert_eq!(e.last_index(letters, a)?, last);
        assert_eq!(e.index(letters, mark)?, none);
        let (folder, bare) = (e.text("/a//"), e.text("/a"));
        assert_eq!(e.trim_end(folder, mark)?, bare);

        // A letter that is not known may be the one that is looked for.
        let texts = e.text_sort();
        let open = Term::from(e.var(CharS, Key::Held));
        let some = e.list(texts, &[open, a])?;
        let holds = e.contains(some, slash)?;
        assert!(holds != yes && holds != no);
        let places = [e.index(some, mark)?, e.index(some, a)?];
        assert!(places.iter().all(|at| ![first, none].contains(at)));
        assert_eq!(e.trim_end(some, mark)?, some);
        Ok(())
    })
}

#[test]
fn at_membership_is_sound_out_of_bounds_and_terminates() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let seqs = e.seq_sort(Sort::INT);
        let s = e.var(seqs, Key::Job(0));
        let p = e.var(IntS, Key::Held);
        let elem = e.at(s, p);
        let mems = e.members(s);
        let inside = e.member(elem, mems)?;
        let len = e.length(s);
        let zero = e.int(0);
        let empty = e.same(len, zero)?;
        let never = e.truth(false);
        // Even for `at(s, p) ∈ members(s)`, an empty sequence has no members.
        let answer = ask(e, &asks, &[empty, inside], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_list_equal_to_a_join_flattens_to_its_parts_joined() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let ints = e.seq_sort(Sort::INT);
        let lists = e.seq_sort(ints.sort());
        let [whole, a, b] = [Key::Pool, Key::Pools, Key::Held].map(|k| e.var(lists, k));
        let joined = e.join(a, b)?;
        let is_joined = e.same(whole, joined)?;
        let (flat, fa, fb) = (e.flatten(whole)?, e.flatten(a)?, e.flatten(b)?);
        let parts = e.join(fa, fb)?;
        let flattened = e.same(flat, parts)?;
        let answer = ask(e, &asks, &[is_joined], flattened, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let first_alone = e.same(flat, fa)?;
        let answer = ask(e, &asks, &[is_joined], first_alone, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_question_whose_models_read_more_than_it_may_ends_with_its_work_spent() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let seqs = e.seq_sort(Sort::INT);
        let s = e.var(seqs, Key::Job(0));
        let (len, many) = (e.length(s), e.int(50_000));
        let long = e.le(many, len)?;
        let long = e.closed(long)?;
        let never = e.truth(false);
        let never = e.closed(never)?;
        // The model is a list of 50,000 values.
        let (answer, left) = e.prove_budget(&asks, &[long], never, &mut (), DEFAULT_BUDGET);
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        let work = DEFAULT_BUDGET - left;
        assert!(work < 1_000, "{work}");
        let (answer, left) = e.prove_budget(&asks, &[long], never, &mut (), 1_000);
        assert!(
            matches!(
                &answer,
                Answer::Unanswered(Unanswered::Withheld(why)) if why.is_search_limit()
            ),
            "{answer:?}"
        );
        assert_eq!(left, 0);
        Ok(())
    })
}

#[test]
fn unconstrained_set_size_avoids_members_limit() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let items = e.opaque_sort();
        let set_s = e.set_sort(Sort::from(items));
        let s = e.var(set_s, Key::Pool);
        let sz = e.size(s);
        let big = e.int(60);
        let flag = e.var(BoolS, Key::Held);
        let large = e.le(big, sz)?;
        let either = e.or(&[flag, large]);
        let never = e.truth(false);
        // Satisfiable with flag=true and size(s)=0 without hitting Limit::Members.
        let answer = ask(e, &asks, &[either], never, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        // Forcing size(s) >= 60 still reports Limit::Members.
        let forced = ask(e, &asks, &[large], never, &mut ())?;
        assert!(
            matches!(forced, Answer::Unanswered(Unanswered::Withheld(_))),
            "{forced:?}"
        );
        Ok(())
    })
}

#[test]
fn data_acyclicity_rejects_direct_seq_and_set_cycles_while_allowing_finite_trees() -> Tested {
    Engine::<Key>::with(|e, asks| {
        // Mutual recursive tree: Part { below: Below }, Below = leaf | split { children: list[Part] }.
        let part = e.opaque_sort();
        let below = e.opaque_sort();
        let part_list = e.seq_sort(Sort::from(part));

        let (below_f, tag_f, children_f) = (e.family(), e.family(), e.family());
        let get_below = e.function(below_f, &[Sort::from(part)], Sort::from(below));
        e.data(part, &Data::Record(vec![get_below]))?;

        let tags = e.finite_sort(NonZeroU32::new(2).unwrap());
        let get_tag = e.function(tag_f, &[Sort::from(below)], tags);
        let get_children = e.function(children_f, &[Sort::from(below)], part_list.sort());
        e.data(
            below,
            &Data::Tagged {
                tag: get_tag,
                variants: vec![vec![], vec![get_children]],
            },
        )?;

        let p = e.var(part, Key::Job(0));
        let b = e.apply(get_below, &[p.into()])?;
        let cs = e
            .apply(get_children, &[b])?
            .narrow::<Sx<'_, SeqS>>()
            .expect("children seq");
        let zero = e.int(0);
        let one = e.int(1);
        let len = e.length(cs);
        let has_one = e.le(one, len)?;
        let first = e.at(cs, zero);
        let self_child = e.same(first, p)?;
        let split_tag = e.apply(get_tag, &[b])?;
        let is_split = e.is(split_tag, tags.value(1).unwrap())?;
        let never = e.truth(false);

        // Cycle Part -> Below -> children[0] == Part must be UNSAT (proved false).
        // The rank facts stated of this cycle leave it standing, so the question is searched again owing every term.
        let cyclic = ask(e, &asks, &[is_split, has_one, self_child], never, &mut ())?;
        assert!(matches!(cyclic, Answer::Proved(_)), "{cyclic:?}");

        // Acyclic 2-node tree (parent -> split([child]), child -> leaf) must be SAT (refuted false).
        let child = e.var(part, Key::Job(1));
        let child_below = e.apply(get_below, &[child.into()])?;
        let child_tag = e.apply(get_tag, &[child_below])?;
        let child_is_leaf = e.is(child_tag, tags.value(0).unwrap())?;
        let has_child = e.same(first, child)?;
        let acyclic = ask(
            e,
            &asks,
            &[is_split, has_one, has_child, child_is_leaf],
            never,
            &mut (),
        )?;
        assert!(matches!(acyclic, Answer::Refuted(_)), "{acyclic:?}");

        // Set-mediated self-cycle: Node { kids: set[Node] }, n ∈ n.kids must be UNSAT.
        let node = e.opaque_sort();
        let node_set = e.set_sort(Sort::from(node));
        let kids_f = e.family();
        let get_kids = e.function(kids_f, &[Sort::from(node)], node_set.sort());
        e.data(node, &Data::Record(vec![get_kids]))?;
        let n = e.var(node, Key::Pool);
        let kids = e
            .apply(get_kids, &[n.into()])?
            .narrow::<Sx<'_, SetS>>()
            .expect("kids set");
        let self_in_kids = e.member(n.into(), kids)?;
        let set_cyclic = ask(e, &asks, &[self_in_kids], never, &mut ())?;
        assert!(matches!(set_cyclic, Answer::Proved(_)), "{set_cyclic:?}");
        Ok(())
    })
}

#[test]
fn a_value_of_records_nested_ten_deep_is_whole() -> Tested {
    const DEPTH: usize = 10;
    Engine::<Key>::with(|e, asks| {
        // Each record holds the next and a truth, and the last a truth alone.
        let sorts: Vec<AnySort<'_>> = (0..DEPTH).map(|_| e.opaque_sort()).collect();
        let mut flags = Vec::new();
        for (at, &sort) in sorts.iter().enumerate() {
            let mut fields = Vec::new();
            if let Some(&inner) = sorts.get(at + 1) {
                let family = e.family();
                fields.push(e.function(family, &[Sort::from(sort)], Sort::from(inner)));
            }
            let family = e.family();
            let flag = e.function(family, &[Sort::from(sort)], Sort::BOOL);
            fields.push(flag);
            flags.push(flag);
            e.data(sort, &Data::Record(fields))?;
        }
        // A fact names the outermost record alone.
        let outer = e.var(sorts[0], Key::State);
        let named = e
            .apply(flags[0], &[outer.into()])?
            .narrow::<Sx<'_, BoolS>>()
            .expect("a truth");
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &[named], never, &mut ())? else {
            panic!("any record refutes it");
        };
        let mut value = e.value(&model, outer.into())?;
        for depth in 0..DEPTH {
            let Value::Data(made) = value else {
                panic!("the record {depth} down is not whole: {value:?}");
            };
            assert_eq!(made.fields.last(), Some(&Value::Bool(depth == 0)));
            value = made.fields[0].clone();
        }
        Ok(())
    })
}

#[test]
fn two_values_of_records_nested_ten_deep_whose_fields_agree_are_equal() -> Tested {
    const DEPTH: usize = 10;
    Engine::<Key>::with(|e, asks| {
        // Each record holds the next and a truth, and the last a truth alone.
        let sorts: Vec<AnySort<'_>> = (0..DEPTH).map(|_| e.opaque_sort()).collect();
        let (mut nexts, mut flags) = (Vec::new(), Vec::new());
        for (at, &sort) in sorts.iter().enumerate() {
            let mut fields = Vec::new();
            if let Some(&inner) = sorts.get(at + 1) {
                let family = e.family();
                let next = e.function(family, &[Sort::from(sort)], Sort::from(inner));
                fields.push(next);
                nexts.push(next);
            }
            let family = e.family();
            let flag = e.function(family, &[Sort::from(sort)], Sort::BOOL);
            fields.push(flag);
            flags.push(flag);
            e.data(sort, &Data::Record(fields))?;
        }
        // One fact reads `x` down to its innermost truth, and another reads
        // `y`'s outermost truth alone, and both fix their truth false.
        let [x, y] = [0, 1].map(|i| e.var(sorts[0], Key::Owner(i)));
        let mut inner: Term<'_> = x.into();
        for &next in &nexts {
            inner = e.apply(next, &[inner])?;
        }
        let mut given = Vec::new();
        for (f, at) in [(flags[DEPTH - 1], inner), (flags[0], y.into())] {
            let read = e.apply(f, &[at])?.narrow::<Sx<'_, BoolS>>();
            given.push(e.not(read.expect("a truth")));
        }
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &given, never, &mut ())? else {
            panic!("any two records refute it");
        };
        assert_eq!(e.value(&model, x.into())?, e.value(&model, y.into())?);
        let same = e.same(x, y)?;
        assert_eq!(e.value(&model, same.into())?, Value::Bool(true));
        Ok(())
    })
}

#[test]
fn a_record_unlike_a_made_one_differs_from_it_in_a_record_it_holds() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (outer, inner) = (e.opaque_sort(), e.opaque_sort());
        let (holding, counting) = (e.family(), e.family());
        let holds = e.function(holding, &[Sort::from(outer)], Sort::from(inner));
        let counts = e.function(counting, &[Sort::from(inner)], Sort::INT);
        e.data(outer, &Data::Record(vec![holds]))?;
        e.data(inner, &Data::Record(vec![counts]))?;
        // No fact reads what `x` holds, and nothing tells the two apart but that.
        let zero = e.int(0);
        let least = e.make(inner, 0, &[zero.into()])?;
        let made = e.make(outer, 0, &[least.into()])?;
        let x = e.var(outer, Key::Owner(0));
        let same = e.same(x, made)?;
        let (apart, never) = (e.not(same), e.truth(false));
        let Answer::Refuted(model) = ask(e, &asks, &[apart], never, &mut ())? else {
            panic!("a record that holds another count is unlike it");
        };
        assert_ne!(e.value(&model, x.into())?, e.value(&model, made.into())?);
        // It is like it where what it holds is.
        let held = e.apply(holds, &[x.into()])?;
        let alike = e.same(held, least)?;
        let answer = ask(e, &asks, &[apart, alike], never, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_value_whose_fields_reach_it_again_ends_in_a_finite_variant() -> Tested {
    Engine::<Key>::with(|e, asks| {
        // Two variants, the first holding one of its own sort and the second
        // none: no fact names a value of it, so each field the first holds
        // reads as the one before it.
        let sort = e.opaque_sort();
        let (tag_f, next_f) = (e.family(), e.family());
        let tag = e.function(tag_f, &[Sort::from(sort)], BoolS);
        let next = e.function(next_f, &[Sort::from(sort)], Sort::from(sort));
        let variants = [vec![next], vec![]];
        e.data(sort, &Data::Either { tag, variants })?;
        let lone = e.var(sort, Key::Pool);
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &[], never, &mut ())? else {
            panic!("no fact refutes it");
        };
        let mut value = e.value(&model, lone.into())?;
        while let Value::Data(made) = &value
            && made.variant == 0
        {
            value = made.fields[0].clone();
        }
        let Value::Data(last) = value else {
            panic!("a value down is not whole: {value:?}");
        };
        assert_eq!(last.variant, 1);
        Ok(())
    })
}

/// How many questions this thread searched again owing every term.
fn fell_back() -> usize {
    SEARCHES.with(|all| {
        (all.borrow().iter())
            .filter(|one| one.owing == Owing::Every)
            .count()
    })
}

#[test]
fn a_read_of_a_written_text_at_a_member_is_the_letter_written_there() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let ints = e.set_sort(Sort::INT);
        let one = e.int(1);
        let places = e.set_of(ints, &[one.into()])?;
        let word = e.text("ab");
        let letter = e.var(CharS, Key::Held);
        // The instance at the member 1 reads `at("ab", 1)` as written,
        // which the store does not fold to the letter.
        let each = Engine::every(e, places, |e, place| {
            let read = e.at(word, an_int(place)?);
            Ok::<_, Failed>(e.same(read, letter)?)
        })?;
        let b = e.char('b');
        let goal = e.same(letter, b)?;
        let answer = ask(e, &asks, &[each], goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        assert_eq!(fell_back(), 0);
        Ok(())
    })
}

#[test]
fn a_line_a_witness_says_contains_a_text_holds_it() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let text = e.text_sort();
        let lists = e.seq_sort(text.sort());
        let lines = e.var(lists, Key::Jobs);
        let usage = e.text("usage");
        let members = e.members(lines);
        // Some line contains "usage": the witness's text holds it through
        // the drop and take that say where, which its value is made of.
        let none = Engine::every(e, members, |e, line| {
            let line: Sx<'_, SeqS> = line.narrow().map_err(Error::from)?;
            let has = e.contains(line, usage)?;
            Ok::<_, Failed>(e.not(has))
        })?;
        let some = e.not(none);
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &[some], never, &mut ())? else {
            panic!("a list with a line that says usage exists");
        };
        let texts: Vec<String> = (e.read(&model, lines)?.iter())
            .filter_map(|line| Value::seq_text(line.as_seq()?))
            .collect();
        assert!(texts.iter().any(|line| line.contains("usage")), "{texts:?}");
        assert_eq!(fell_back(), 0);
        Ok(())
    })
}

#[test]
fn a_joined_text_contains_each_run_of_its_parts() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let texts = e.text_sort();
        let (start, end) = (e.var(texts, Key::Jobs), e.var(texts, Key::Pool));
        let between = e.text(": ");
        let head = e.join(start, between)?;
        let whole = e.join(head, end)?;
        for part in [between, start, end, head, e.text(""), e.text(" ")] {
            let holds = e.contains(whole, part)?;
            let answer = ask(e, &asks, &[], holds, &mut ())?;
            assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        }
        // No run of the parts is `end` and then `start`.
        let turned = e.join(end, start)?;
        for part in [turned, e.text("; ")] {
            let holds = e.contains(whole, part)?;
            let answer = ask(e, &asks, &[], holds, &mut ())?;
            assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        }
        // One equal to a join of them does as well.
        let text = e.var(texts, Key::Held);
        let is_whole = e.same(text, whole)?;
        let holds = e.contains(text, end)?;
        let answer = ask(e, &asks, &[is_whole], holds, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_member_of_a_set_whose_members_are_each_listed_is_listed() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (ints, lists) = (e.set_sort(Sort::INT), e.seq_sort(Sort::INT));
        let (picked, list) = (e.var(ints, Key::Pool), e.var(lists, Key::Jobs));
        let one = e.var(IntS, Key::Held);
        let zero = e.int(0);
        let listed = e.members(list);
        // Each picked int is a positive one of the list: the instance of
        // the inner `∃` at a picked member is what the search holds.
        let each = Engine::every(e, picked, |e, picked| {
            let picked = an_int(picked)?;
            let none = Engine::every(e, listed, |e, held| {
                let held = an_int(held)?;
                let both = [e.lt(zero, held)?, e.same(picked, held)?];
                let both = e.and(&both);
                Ok::<_, Failed>(e.not(both))
            })?;
            Ok::<_, Failed>(e.not(none))
        })?;
        let inside = e.member(one.into(), picked)?;
        let never = e.truth(false);
        let Answer::Refuted(model) = ask(e, &asks, &[each, inside], never, &mut ())? else {
            panic!("a set of positive ints a list holds exists");
        };
        let (value, held) = (e.read(&model, one)?, e.read(&model, list)?);
        assert!(value > Rational::from(0));
        assert!(held.contains(&Value::Num(value)), "{value:?} in {held:?}");
        assert_eq!(fell_back(), 0);
        Ok(())
    })
}

#[test]
fn a_family_at_new_sorts_made_after_a_mark_is_made_again_after_going_back() -> Result<(), Error> {
    let mut store = Store::<Key>::new();
    let param = held::AnySort::new(store.fresh_sort());
    let boxes = store.data_family(Key::Pools, &[param])?;
    let holding = store.family();
    let held = store.function_at(holding, &[boxes.into()], param.into());
    store.declare(boxes, Data::Record(vec![held]))?;
    let mark = store.mark();
    store.data_at(boxes, &[Sort::INT])?;
    store.back_to(mark);
    // A function made next takes the place the instance's field took.
    let other = store.family();
    store.function_at(other, &[Sort::INT], Sort::INT);
    let again = store.data_at(boxes, &[Sort::INT])?;
    let data = store.data(again.into()).expect("the instance is data");
    for &f in data.variants().iter().flatten() {
        assert_eq!(*store.function(f).takes, [again.into()]);
    }
    Ok(())
}

/// A question built in an engine: its givens and its goal.
type Question =
    for<'s> fn(&mut Engine<'s, Key>) -> Result<(Vec<Sx<'s, BoolS>>, Sx<'s, BoolS>), Failed>;

/// Two paths that differ and have one parent.
fn two_paths_of_one_parent<'s>(
    e: &mut Engine<'s, Key>,
) -> Result<(Vec<Sx<'s, BoolS>>, Sx<'s, BoolS>), Failed> {
    let text = e.text_sort();
    let dir = e.text("~/.local/bin");
    let [p1, p2] = [Key::Job(0), Key::Job(1)].map(|k| e.var(text, k));
    let (par1, par2) = (path_parent(e, p1)?, path_parent(e, p2)?);
    let same = e.same(p1, p2)?;
    let given = vec![e.same(par1, dir)?, e.same(par2, dir)?, e.not(same)];
    Ok((given, e.truth(false)))
}

/// An int whose double is 7.
fn an_odd_double<'s>(
    e: &mut Engine<'s, Key>,
) -> Result<(Vec<Sx<'s, BoolS>>, Sx<'s, BoolS>), Failed> {
    let family = e.family();
    let double = e.function(family, &[Sort::INT], Sort::INT);
    e.computed(double);
    let x = e.var(IntS, Key::Held);
    let doubled = an_int(e.apply(double, &[x.into()])?)?;
    let seven = e.int(7);
    Ok((vec![e.same(doubled, seven)?], e.truth(false)))
}

/// Each search of the question, in an engine of its own, whose first
/// search takes the part `first` of the work, or which has none.
fn searches(
    question: Question,
    first: Option<u64>,
    computes: &mut dyn for<'s> Computes<'s>,
) -> Result<Vec<Searched>, Failed> {
    FIRST.with(|part| part.set(first));
    SEARCHES.with(RefCell::take);
    Engine::<Key>::with(|e, asks| {
        let (given, goal) = question(e)?;
        ask(e, &asks, &given, goal, computes)?;
        Ok(SEARCHES.with(RefCell::take))
    })
}

#[test]
fn a_question_searched_again_is_searched_as_owing_every_term_alone() -> Tested {
    let questions: [(Question, &mut dyn for<'s> Computes<'s>); 2] = [
        (two_paths_of_one_parent, &mut ()),
        (an_odd_double, &mut Doubles),
    ];
    for (question, computes) in questions {
        let alone = searches(question, None, computes)?;
        // A first search with no work, and one with its part that does
        // not answer, leave the second as if it were the only one.
        for first in [u64::MAX, 4] {
            let again = searches(question, Some(first), computes)?;
            let [read, every] = &again[..] else {
                panic!("one search and one again: {again:?}");
            };
            assert_eq!(read.owing, Owing::Read);
            assert_eq!(std::slice::from_ref(every), &alone[..]);
        }
    }
    Ok(())
}

#[test]
fn seq_count_is_congruent_algebraic_and_model_exact() -> Tested {
    fn count_pos<'s>(e: &mut Engine<'s, Key>, seq: Sx<'s, SeqS>) -> Result<Sx<'s, IntS>, Failed> {
        let zero = e.int(0);
        let yes = e.truth(true);
        let counted = Engine::seq_count(e, seq, |e, elem| {
            let n = an_int(elem)?;
            let pred = e.lt(zero, n)?;
            Ok::<_, Failed>(([yes, yes, pred], ()))
        })?;
        Ok(counted.count)
    }

    Engine::<Key>::with(|e, asks| {
        let lists = e.seq_sort(Sort::INT);
        let a = e.var(lists, Key::Job(0));
        let b = e.var(lists, Key::Job(1));
        let x = e.var(IntS, Key::Job(2));
        let idx = e.var(IntS, Key::Job(3));
        let zero = e.int(0);
        let one = e.int(1);
        let cap = e.int(100);

        // 1. Congruence: equal lists give equal counts in 0 fallbacks.
        let ca = count_pos(e, a)?;
        let cb = count_pos(e, b)?;
        let eq_lists = e.same(a, b)?;
        let eq_counts = e.same(ca, cb)?;
        assert!(matches!(
            ask(e, &asks, &[eq_lists], eq_counts, &mut ())?,
            Answer::Proved(_)
        ));
        assert_eq!(fell_back(), 0);

        // 2. Append algebraic law: `count(a) <= 100 /\ x <= 0 => count(a ++ [x]) <= 100`.
        let unit = e.list(lists, &[x.into()])?;
        let joined = e.join(a, unit)?;
        let cj = count_pos(e, joined)?;
        let under_cap = e.le(ca, cap)?;
        let not_pos = e.le(x, zero)?;
        let joined_under = e.le(cj, cap)?;
        assert!(matches!(
            ask(e, &asks, &[under_cap, not_pos], joined_under, &mut ())?,
            Answer::Proved(_)
        ));

        // 3. Drop-1 + append eviction: `len(a) >= 1 /\ a[0] > 0 /\ count(a) <= 100 => count(drop(a, 1) ++ [x]) <= 100`.
        let len_a = e.length(a);
        let nonempty = e.le(one, len_a)?;
        let head = an_int(e.at(a, zero))?;
        let head_pos = e.lt(zero, head)?;
        let dropped = e.drop(a, one);
        let evicted = e.join(dropped, unit)?;
        let ce = count_pos(e, evicted)?;
        let evicted_under = e.le(ce, cap)?;
        assert!(matches!(
            ask(
                e,
                &asks,
                &[under_cap, nonempty, head_pos],
                evicted_under,
                &mut ()
            )?,
            Answer::Proved(_)
        ));

        // 4. Witness law: `forall m in members(a). m <= 0 => count(a) = 0`.
        let mems = e.members(a);
        let all_nonpos = Engine::every(e, mems, |e, elem| {
            let n = an_int(elem)?;
            Ok::<_, Failed>(e.le(n, zero)?)
        })?;
        let ca_zero = e.same(ca, zero)?;
        assert!(matches!(
            ask(e, &asks, &[all_nonpos], ca_zero, &mut ())?,
            Answer::Proved(_)
        ));

        // 5. Symbolic index law: `count(a) = 0 /\ 0 <= idx < len(a) => a[idx] <= 0`.
        let lo = e.le(zero, idx)?;
        let hi = e.lt(idx, len_a)?;
        let at_idx = an_int(e.at(a, idx))?;
        let at_nonpos = e.le(at_idx, zero)?;
        assert!(matches!(
            ask(e, &asks, &[ca_zero, lo, hi], at_nonpos, &mut ())?,
            Answer::Proved(_)
        ));

        // 6. Model-exact refutation: `count(a) <= 100 /\ x > 0` does NOT imply `count(a ++ [x]) <= 100`.
        let x_pos = e.lt(zero, x)?;
        let Answer::Refuted(model) = ask(e, &asks, &[under_cap, x_pos], joined_under, &mut ())?
        else {
            panic!("appending a positive element at cap 100 must refute");
        };
        let a_vals = e.read(&model, a)?;
        let pos_count = a_vals
            .iter()
            .filter(|v| v.as_int().is_some_and(|n| n > 0))
            .count();
        assert_eq!(
            pos_count, 100,
            "counterexample list must have 100 positive ints"
        );
        Ok(())
    })
}

#[test]
fn large_record_lazy_fields_prove_read_field_and_confirm_all_fields_in_models() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let sort = e.opaque_sort();
        let mut getters = Vec::with_capacity(10);
        for _ in 0..10 {
            let fam = e.family();
            getters.push(e.function(fam, &[sort.into()], Sort::INT));
        }
        e.data(sort, &Data::Record(getters.clone()))?;
        let vars: Vec<Sx<'_, IntS>> = (0..10).map(|i| e.var(IntS, Key::Job(i))).collect();
        let fields: Vec<Term<'_>> = vars.iter().map(|&v| v.into()).collect();
        let made = e.make(sort, 0, &fields)?;
        let r0 = an_int(e.apply(getters[0], &[made.into()])?)?;
        let eq0 = e.same(r0, vars[0])?;
        assert!(matches!(
            ask(e, &asks, &[], eq0, &mut ())?,
            Answer::Proved(_)
        ));

        // Refuting a goal on field 0 still produces a model where unread field 7 matches `vars[7]`.
        let zero = e.int(0);
        let seven = e.int(7);
        let v7_is_7 = e.same(vars[7], seven)?;
        let v0_is_0 = e.same(r0, zero)?;
        let Answer::Refuted(model) = ask(e, &asks, &[v7_is_7], v0_is_0, &mut ())? else {
            panic!("r0 need not be 0");
        };
        let Value::Data(data) = e.value(&model, made.into())? else {
            panic!("expected whole data value");
        };
        assert_eq!(data.fields.len(), 10);
        assert_eq!(data.fields[7].as_int(), Some(7));
        Ok(())
    })
}

#[test]
fn nested_large_record_constructed_in_forall_law_proves_inequality_on_unread_field() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let inner = e.opaque_sort();
        let mut inner_getters = Vec::with_capacity(10);
        for _ in 0..10 {
            let fam = e.family();
            inner_getters.push(e.function(fam, &[inner.into()], Sort::INT));
        }
        e.data(inner, &Data::Record(inner_getters))?;

        let outer = e.opaque_sort();
        let outer_fam = e.family();
        let outer_getter = e.function(outer_fam, &[outer.into()], inner.into());
        e.data(outer, &Data::Record(vec![outer_getter]))?;

        let mark_fam = e.family();
        let mark_fn = e.function(mark_fam, &[Sort::INT], Sort::BOOL);
        let x = e.var(outer, Key::Job(0));
        let y = e.var(outer, Key::Job(1));
        let k = e.var(IntS, Key::Job(2));
        let zero = e.int(0);
        let seven = e.int(7);
        let nine = e.int(999);

        let law_x = Engine::law(e, &[], Unfolds::Reached, &[Sort::INT], |e, vars| {
            let mut fields: Vec<Term<'_>> = vec![zero.into(); 10];
            fields[0] = vars[0];
            fields[7] = seven.into();
            let m_in = e.make(inner, 0, &fields)?;
            let m_out = e.make(outer, 0, &[m_in.into()])?;
            let trig = e.apply(mark_fn, &[vars[0]])?;
            let holds = e.same(x, m_out)?;
            Ok::<_, Failed>((
                Stated {
                    holds,
                    triggers: vec![vec![trig]],
                },
                (),
            ))
        })?
        .0;
        let law_y = Engine::law(e, &[], Unfolds::Reached, &[Sort::INT], |e, vars| {
            let mut fields: Vec<Term<'_>> = vec![zero.into(); 10];
            fields[0] = vars[0];
            fields[7] = nine.into();
            let m_in = e.make(inner, 0, &fields)?;
            let m_out = e.make(outer, 0, &[m_in.into()])?;
            let trig = e.apply(mark_fn, &[vars[0]])?;
            let holds = e.same(y, m_out)?;
            Ok::<_, Failed>((
                Stated {
                    holds,
                    triggers: vec![vec![trig]],
                },
                (),
            ))
        })?
        .0;
        let fired: Sx<'_, BoolS> = e
            .apply(mark_fn, &[k.into()])?
            .narrow()
            .map_err(Error::from)?;
        let same_xy = e.same(x, y)?;
        let neq_xy = e.not(same_xy);
        assert!(matches!(
            ask(e, &asks, &[law_x, law_y, fired], neq_xy, &mut ())?,
            Answer::Proved(_)
        ));
        Ok(())
    })
}

/// The sizes of two filters of one set are compared where one filter's
/// members all pass the other, whatever shows that they do.
#[test]
fn a_filter_is_no_larger_than_one_its_members_pass() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let int_sets = e.set_sort(Sort::INT);
        let set = e.var(int_sets, Key::Jobs);
        let yes = e.truth(true);
        let (mut given, mut sizes) = (Vec::new(), Vec::new());
        for least in [3, 0] {
            let least = e.int(least);
            let kept = Engine::set_filter(e, set, |e, elem| {
                let passes = e.lt(least, an_int(elem)?)?;
                Ok::<_, Failed>(([yes, yes, passes], ()))
            })?;
            given.extend([kept.within, kept.exact]);
            sizes.push(e.size(kept.filtered));
        }
        let (goal, back) = (e.le(sizes[0], sizes[1])?, e.le(sizes[1], sizes[0])?);
        let answer = ask(e, &asks, &given, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let answer = ask(e, &asks, &given, back, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

/// A set of values of another's members is no larger than the members it is
/// of, and may be smaller.
#[test]
fn an_image_is_no_larger_than_the_members_it_is_of() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let int_sets = e.set_sort(Sort::INT);
        let [set, image] = [Key::Jobs, Key::Held].map(|key| e.var(int_sets, key));
        let (zero, one, yes) = (e.int(0), e.int(1), e.truth(true));
        let mut takes = None;
        let back = Engine::every(e, image, |e, value| {
            let never = Engine::every(e, set, |e, elem| {
                let n = an_int(elem)?;
                let (positive, next) = (e.lt(zero, n)?, e.add(n, one)?);
                takes = Some((elem, positive));
                let same = e.same(next, an_int(value)?)?;
                let both = e.and(&[positive, same]);
                Ok::<_, Failed>(e.not(both))
            })?;
            Ok::<_, Failed>(e.not(never))
        })?;
        e.image_of(back, (image, set), takes)?;
        let kept = Engine::set_filter(e, set, |e, elem| {
            Ok::<_, Failed>(([yes, yes, e.lt(zero, an_int(elem)?)?], ()))
        })?;
        let given = [back, kept.within, kept.exact];
        let (size, most) = (e.size(image), e.size(kept.filtered));
        let (goal, back) = (e.le(size, most)?, e.le(most, size)?);
        let answer = ask(e, &asks, &given, goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        let answer = ask(e, &asks, &given, back, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn seq_count_and_set_filter_refuse_open_binder_boundary() -> Tested {
    Engine::<Key>::with(|e, _| {
        let int_lists = e.seq_sort(Sort::INT);
        let int_sets = e.set_sort(Sort::INT);
        let list = e.var(int_lists, Key::Job(0));
        let set = e.var(int_sets, Key::Job(1));
        let yes = e.truth(true);
        let _ = Engine::every(e, set, |e, outer| {
            let list_err = Engine::seq_count(e, list, |e, elem| {
                let same = e.same(elem, outer)?;
                Ok::<_, Failed>(([yes, yes, same], ()))
            });
            assert!(
                list_err.is_err(),
                "seq_count inside open binder must return Err"
            );
            let filter_err = Engine::set_filter(e, set, |e, elem| {
                let same = e.same(elem, outer)?;
                Ok::<_, Failed>(([yes, yes, same], ()))
            });
            assert!(
                filter_err.is_err(),
                "set_filter inside open binder must return Err"
            );
            Ok::<_, Failed>(yes)
        })?;
        Ok(())
    })
}

#[test]
fn maps_that_read_alike_under_each_key_are_one() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let optional = e.data_family(Key::Owner(0), &[])?;
        let (presence, holding) = (e.family(), e.family());
        let present = e.function(presence, &[Sort::from(optional)], BoolS);
        let held = e.function(holding, &[Sort::from(optional)], Sort::INT);
        let data = Data::Either {
            tag: present,
            variants: [Vec::new(), vec![held]],
        };
        e.data(optional, &data)?;
        let none = e.make(optional, 0, &[])?;
        let to_ints = e.map_sort(Sort::INT, Sort::INT);
        let [m, n] = [Key::Pool, Key::Pools].map(|k| e.var(to_ints, k));
        let (of_m, of_n) = (e.keys(m), e.keys(n));
        // What each map reads as under the key: a value made under the binder.
        let alike = Engine::every(e, of_m, |e, k| {
            let mut reads = Vec::new();
            for (map, keys) in [(m, of_m), (n, of_n)] {
                let (there, got) = (e.member(k, keys)?, e.get(map, k)?);
                let some = e.make(optional, 1, &[got])?;
                reads.push(e.ite(there, Term::from(some), Term::from(none))?);
            }
            Ok::<_, Failed>(e.same(reads[0], reads[1])?)
        })?;
        let (keys, goal) = (e.same(of_m, of_n)?, e.same(m, n)?);
        let answer = ask(e, &asks, &[keys, alike], goal, &mut ())?;
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        // Without the premise, two maps of one set of keys may differ.
        let answer = ask(e, &asks, &[keys], goal, &mut ())?;
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn a_map_may_differ_from_one_that_is_empty() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let to_ints = e.map_sort(Sort::INT, Sort::INT);
        let [m, n] = [Key::Pool, Key::Pools].map(|k| e.var(to_ints, k));
        let none = e.empty_map(to_ints);
        let (empty, goal) = (e.same(n, none)?, e.same(m, n)?);
        let Answer::Refuted(model) = ask(e, &asks, &[empty], goal, &mut ())? else {
            panic!("a map may hold a key the empty one lacks");
        };
        assert_eq!(e.value(&model, n.into())?, Value::Map(BTreeMap::new()));
        assert_ne!(e.value(&model, m.into())?, Value::Map(BTreeMap::new()));
        Ok(())
    })
}

/// Facts, and the ints of the chain they state.
type Chain<'s> = (Vec<Sx<'s, BoolS>>, Vec<Sx<'s, IntS>>);

/// `x0 = 0` and each of the next variables one more than the one before,
/// with `aside` facts of other variables that no proof about these needs.
fn a_chain_among<'s>(e: &mut Engine<'s, Key>, long: u8, aside: u8) -> Result<Chain<'s>, Failed> {
    let (zero, one) = (e.int(0), e.int(1));
    let chain: Vec<_> = (0..=long).map(|n| e.var(IntS, Key::Job(n))).collect();
    let mut given = Vec::new();
    for n in 0..aside {
        let [a, b] = [n, n + 1].map(|n| e.var(IntS, Key::Owner(n)));
        given.push(e.le(a, b)?);
    }
    given.push(e.same(chain[0], zero)?);
    for pair in chain.windows(2) {
        let next = e.add(pair[0], one)?;
        given.push(e.same(pair[1], next)?);
    }
    Ok((given, chain))
}

/// A question asked of few of its givens is proved from the ones it needs,
/// named by their places among all of them.
#[test]
fn a_goal_is_proved_from_the_few_givens_it_rests_on() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (given, chain) = a_chain_among(e, 3, 40)?;
        let two = e.int(2);
        let goal = e.same(chain[2], two)?;
        let closed = (given.iter().map(|one| e.closed(*one))).collect::<Result<Vec<_>, _>>()?;
        let goal = e.closed(goal)?;
        let question = e.question(&asks, &closed, goal, DEFAULT_BUDGET)?;
        let few = question.asked_of_few(e, &mut Caller(&mut ()), DEFAULT_BUDGET);
        let Some(Answer::Proved(mut used)) = few else {
            panic!("the chain's start and first two steps prove it");
        };
        used.sort_unstable();
        assert_eq!(used, [40, 41, 42]);
        Tested::Ok(())
    })
}

/// A model of the few givens told answers only where it holds the others,
/// so a goal that fails is refuted by a model of every given.
#[test]
fn a_goal_that_fails_is_refuted_by_a_model_of_every_given() -> Tested {
    Engine::<Key>::with(|e, asks| {
        let (given, chain) = a_chain_among(e, 3, 6)?;
        let two = e.int(2);
        let goal = e.same(chain[3], two)?;
        let closed = (given.iter().map(|one| e.closed(*one))).collect::<Result<Vec<_>, _>>()?;
        let goal = e.closed(goal)?;
        let question = e.question(&asks, &closed, goal, DEFAULT_BUDGET)?;
        let few = question.asked_of_few(e, &mut Caller(&mut ()), DEFAULT_BUDGET);
        let Some(Answer::Refuted(model)) = few else {
            panic!("the chain's last is 3");
        };
        for one in given {
            assert!(e.read(&model, one)?, "a given fails in the model");
        }
        assert_eq!(e.read(&model, chain[3])?, Rational::from(3));
        Tested::Ok(())
    })
}
