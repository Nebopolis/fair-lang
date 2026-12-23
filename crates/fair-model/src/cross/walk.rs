//! What a goal of a machine's reach claims, as one question of the consts
//! that choose among its states: the reach written out, step by step, over
//! its recorded cases.

use fair_core::question::{AtState, Case, Machine, Question, Term};

/// Whether the guard of a case can hold.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Can {
    /// It cannot.
    Never,
    /// It is not known.
    Maybe,
    /// It can.
    Holds,
}

/// What a goal asks of a state of a machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reach {
    /// That the initial state reaches it.
    Reached,
    /// That a case leaves it, for another state or out of the machine,
    /// wherever the initial state reaches it.
    Left,
}

/// A machine with, for each case, whether its guard can hold.
pub(super) struct Followed<'q> {
    pub(super) machine: &'q Machine,
    pub(super) can: Vec<Can>,
}

fn truth(v: bool) -> Term {
    Term::Truth { v }
}

fn op(op: &str, args: Vec<Term>) -> Term {
    Term::Op {
        op: op.to_owned(),
        args,
    }
}

/// That both hold.
fn both(a: Term, b: Term) -> Term {
    match (&a, &b) {
        (Term::Truth { v: true }, _) => b,
        (_, Term::Truth { v: true }) => a,
        (Term::Truth { v: false }, _) | (_, Term::Truth { v: false }) => truth(false),
        _ => op("and", vec![a, b]),
    }
}

/// That one of `each` holds.
fn any(each: impl IntoIterator<Item = Term>) -> Term {
    each.into_iter()
        .fold(truth(false), |all, one| match (&all, &one) {
            (Term::Truth { v: false }, _) => one,
            (_, Term::Truth { v: false }) => all,
            (Term::Truth { v: true }, _) | (_, Term::Truth { v: true }) => truth(true),
            _ => op("or", vec![all, one]),
        })
}

/// Whether `term`, made here, reads the name `of`.
fn reads(term: &Term, of: &str) -> bool {
    match term {
        Term::Var { name } => name == of,
        Term::Op { args, .. } => args.iter().any(|arg| reads(arg, of)),
        Term::Let { value, then, .. } => reads(value, of) || reads(then, of),
        _ => false,
    }
}

/// That `state` is one of `among`, whose consts take the states they name.
fn is_in(among: &[AtState], state: &str) -> Term {
    let named = among.iter().filter(|one| one.state == state);
    any(named.map(|one| {
        one.chosen
            .first()
            .map_or(truth(true), |of| of.claim.clone())
    }))
}

impl Followed<'_> {
    /// Each case whose guard is at least as sure as `sure`.
    fn cases(&self, sure: Can) -> impl Iterator<Item = &Case> {
        let cases = self.machine.cases.iter().zip(&self.can);
        cases.filter_map(move |(case, can)| (*can >= sure).then_some(case))
    }

    /// Each state the machine names.
    fn states(&self) -> Vec<&str> {
        let cases = self.machine.cases.iter();
        let named = cases.flat_map(|case| case.from.iter().chain(&case.to));
        let mut states: Vec<&str> = (self.machine.initial.iter().chain(named))
            .map(|at| at.state.as_str())
            .collect();
        states.sort_unstable();
        states.dedup();
        states
    }

    /// `read` of whether the initial state reaches `state` over the cases at
    /// least as sure as `sure`: each state's reach in one more case is a name
    /// for the next, where it is no known truth.
    fn reached(&self, state: &str, sure: Can, read: impl FnOnce(Term) -> Term) -> Term {
        let states = self.states();
        let mut now: Vec<Term> = (states.iter())
            .map(|state| is_in(&self.machine.initial, state))
            .collect();
        let mut names: Vec<(String, Term)> = Vec::new();
        // A path that reaches a state passes each state at most once.
        for round in 1..states.len() {
            let next: Vec<Term> = (states.iter().enumerate())
                .map(|(nth, state)| {
                    let entered = self.cases(sure).map(|case| {
                        let left = states
                            .iter()
                            .zip(&now)
                            .map(|(before, was)| both(is_in(&case.from, before), was.clone()));
                        both(any(left), is_in(&case.to, state))
                    });
                    any(std::iter::once(now[nth].clone()).chain(entered))
                })
                .collect();
            if next == now {
                break;
            }
            now = (next.into_iter().enumerate())
                .map(|(nth, one)| {
                    if matches!(one, Term::Truth { .. } | Term::Var { .. }) {
                        return one;
                    }
                    let name = format!("reached {nth} in {round}");
                    names.push((name.clone(), one));
                    Term::Var { name }
                })
                .collect();
        }
        let of = states.iter().position(|one| *one == state);
        let last = of.map_or(truth(false), |of| now[of].clone());
        (names.into_iter().rev()).fold(read(last), |then, (name, value)| {
            if !reads(&then, &name) {
                return then;
            }
            Term::Let {
                name,
                value: Box::new(value),
                then: Box::new(then),
            }
        })
    }

    /// That a case at least as sure as `sure` leaves `state` for another, or
    /// out of the machine.
    fn left(&self, state: &str, sure: Can) -> Term {
        any(self.cases(sure).map(|case| {
            let other: Vec<&str> = (case.to.iter())
                .map(|to| to.state.as_str())
                .filter(|to| *to != state)
                .collect();
            let elsewhere = any(other.into_iter().map(|to| is_in(&case.to, to)));
            both(
                is_in(&case.from, state),
                any([truth(case.exits), elsewhere]),
            )
        }))
    }

    /// What `asked` claims of `state` with the cases that may be taken on
    /// the side that makes it hold least, where `strict`, or else on the side
    /// that makes it hold most: it holds where the first always does, and
    /// breaks where the second may not.
    pub(super) fn claims(&self, asked: Reach, state: &str, strict: bool) -> Question {
        let (least, most) = if strict {
            (Can::Holds, Can::Maybe)
        } else {
            (Can::Maybe, Can::Holds)
        };
        let claim = match asked {
            Reach::Reached => self.reached(state, least, |reached| reached),
            Reach::Left => {
                let left = self.left(state, least);
                self.reached(state, most, |reached| match (&reached, &left) {
                    (Term::Truth { v: false }, _) | (_, Term::Truth { v: true }) => truth(true),
                    (Term::Truth { v: true }, _) => left,
                    _ => op("implies", vec![reached, left]),
                })
            }
        };
        let mut question = Question {
            part: "reach".to_owned(),
            asks: "always".to_owned(),
            values: Vec::new(),
            functions: Vec::new(),
            given: Vec::new(),
            shares: Vec::new(),
            claim,
            notes: Vec::new(),
            lacks: Vec::new(),
        };
        let cases = self.machine.cases.iter();
        let named = cases.flat_map(|case| case.from.iter().chain(&case.to));
        let chosen = (self.machine.initial.iter().chain(named)).flat_map(|at| &at.chosen);
        for one in chosen {
            add(&mut question.values, &one.values);
            add(&mut question.functions, &one.functions);
            add(&mut question.given, &one.given);
            add(&mut question.shares, &one.shares);
            add(&mut question.lacks, &one.lacks);
        }
        question
    }
}

/// Adds to `all` each of `more` it lacks.
fn add<T: Clone + PartialEq>(all: &mut Vec<T>, more: &[T]) {
    for one in more {
        if !all.contains(one) {
            all.push(one.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use fair_core::question::{AtState, Case, Machine, Term};

    use super::{Can, Followed, Reach, truth};

    fn at(states: &[&str]) -> Vec<AtState> {
        let each = states.iter().map(|state| AtState {
            state: (*state).to_owned(),
            chosen: Vec::new(),
        });
        each.collect()
    }

    fn case(from: &[&str], to: &[&str]) -> Case {
        Case {
            from: at(from),
            to: at(to),
            exits: false,
            guard: Vec::new(),
        }
    }

    /// What is shown of a claim, and what is denied: none where neither.
    fn settled(followed: &Followed<'_>, asked: Reach, state: &str) -> Option<bool> {
        let shown = followed.claims(asked, state, true).claim;
        let denied = followed.claims(asked, state, false).claim;
        match (shown, denied) {
            (Term::Truth { v: true }, _) => Some(true),
            (_, Term::Truth { v: false }) => Some(false),
            _ => None,
        }
    }

    #[test]
    fn a_state_is_reached_and_left_by_the_cases_whose_guards_can_hold() {
        let machine = Machine {
            name: "m".to_owned(),
            initial: at(&["a"]),
            cases: vec![
                case(&["a"], &["b"]),
                case(&["b"], &["c"]),
                case(&["b"], &["d"]),
                case(&["b"], &["e"]),
                // `c` only ever stays where it is.
                case(&["c"], &["c"]),
                case(&["d"], &["d"]),
                case(&["e"], &["a"]),
            ],
            gap: Vec::new(),
        };
        let can = vec![
            Can::Holds,
            Can::Holds,
            Can::Never,
            Can::Maybe,
            Can::Holds,
            Can::Holds,
            Can::Maybe,
        ];
        let followed = Followed {
            machine: &machine,
            can,
        };
        for (state, reached, left) in [
            ("a", Some(true), Some(true)),
            ("b", Some(true), Some(true)),
            ("c", Some(true), Some(false)),
            // Nothing reaches `d`, so it is left wherever it is reached.
            ("d", Some(false), Some(true)),
            ("e", None, None),
        ] {
            assert_eq!(
                settled(&followed, Reach::Reached, state),
                reached,
                "{state}"
            );
            assert_eq!(settled(&followed, Reach::Left, state), left, "{state}");
        }
    }

    #[test]
    fn a_reach_that_rests_on_a_const_is_a_claim_of_the_const() {
        let mut to = at(&["b", "c"]);
        for one in &mut to {
            let claim = Term::Var {
                name: format!("takes {}", one.state),
            };
            let mut chosen = Followed {
                machine: &Machine {
                    name: "m".to_owned(),
                    initial: Vec::new(),
                    cases: Vec::new(),
                    gap: Vec::new(),
                },
                can: Vec::new(),
            }
            .claims(Reach::Reached, "a", true);
            chosen.claim = claim;
            one.chosen = vec![chosen];
        }
        let machine = Machine {
            name: "m".to_owned(),
            initial: at(&["a"]),
            cases: vec![Case {
                from: at(&["a"]),
                to,
                exits: false,
                guard: Vec::new(),
            }],
            gap: Vec::new(),
        };
        let followed = Followed {
            machine: &machine,
            can: vec![Can::Holds],
        };
        let claim = followed.claims(Reach::Reached, "b", true).claim;
        assert!(format!("{claim:?}").contains("takes b"), "{claim:?}");
        assert!(!format!("{claim:?}").contains("takes c"), "{claim:?}");
        assert_eq!(
            followed.claims(Reach::Reached, "a", true).claim,
            truth(true)
        );
    }
}
