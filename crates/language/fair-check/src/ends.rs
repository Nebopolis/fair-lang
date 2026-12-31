//! Whether functions that call each other end. They do where an endless chain
//! of their calls would make some value less without end, which none can be.
//! The condition of a type is a function here, of the value it is asked of.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// What a call hands on of a parameter.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Held {
    /// The same value.
    Same,
    /// A part of it, or a lesser number that its type keeps above some other.
    Less,
}

/// What a call hands on: of a parameter of the caller and one of the function
/// called, each by its place, what the second takes of the first.
pub(crate) type HandsOn = BTreeMap<(usize, usize), Held>;

/// A call that one function makes of another.
pub(crate) struct Call<F> {
    pub(crate) from: F,
    pub(crate) to: F,
    pub(crate) hands_on: HandsOn,
}

/// Calls each made by the function that the one before it calls.
struct Chain<F> {
    from: F,
    to: F,
    hands_on: HandsOn,
    /// Each by its place among all calls.
    calls: Vec<usize>,
}

impl<F: Copy + Ord> Chain<F> {
    /// The chain with the call at `at` after it.
    fn then(&self, at: usize, call: &Call<F>) -> Chain<F> {
        let mut hands_on = HandsOn::new();
        for (&(first, between), &before) in &self.hands_on {
            for (last, after) in next_of(&call.hands_on, between) {
                let held = hands_on.entry((first, last)).or_insert(Held::Same);
                *held = (*held).max(before).max(after);
            }
        }
        let mut calls = self.calls.clone();
        calls.push(at);
        Chain {
            from: self.from,
            to: call.to,
            hands_on,
            calls,
        }
    }

    /// Whether it hands on no more than `other` does between the same two
    /// functions, so that `other` ends where it does.
    fn hands_on_no_more(&self, other: &Chain<F>) -> bool {
        (self.hands_on.iter()).all(|(of, held)| other.hands_on.get(of) >= Some(held))
    }

    /// Whether the chain comes back to where it starts and may be made again
    /// and again, with no parameter that comes back to itself less.
    fn is_endless(&self) -> bool {
        let less = |(&(from, to), held): (&(usize, usize), &Held)| {
            let after = |at| next_of(&self.hands_on, at).map(|(next, _)| next);
            *held == Held::Less && reached(to, after).contains(&from)
        };
        self.from == self.to && !self.hands_on.iter().any(less)
    }
}

/// Each parameter that takes what `from` holds, with what of it it takes.
fn next_of(hands_on: &HandsOn, from: usize) -> impl Iterator<Item = (usize, Held)> + '_ {
    (hands_on.range((from, 0)..(from + 1, 0))).map(|(&(_, to), &held)| (to, held))
}

/// What `next` leads to from `start`, itself included.
fn reached<F: Copy + Ord, I: Iterator<Item = F>>(start: F, next: impl Fn(F) -> I) -> BTreeSet<F> {
    let mut met = BTreeSet::from([start]);
    let mut open = vec![start];
    while let Some(at) = open.pop() {
        open.extend(next(at).filter(|to| met.insert(*to)));
    }
    met
}

/// The most chains of one design's calls that are told apart.
const MOST_CHAINS: usize = 1 << 14;

/// The calls, by their place in `calls`, of each chain that comes back to the
/// function it starts at and may be made without end. All that come back where
/// the chains are too many to tell apart.
pub(crate) fn endless<F: Copy + Ord>(calls: &[Call<F>]) -> BTreeSet<usize> {
    let of = |from: F| calls.iter().filter(move |call| call.from == from);
    let back: Vec<(usize, &Call<F>)> = (calls.iter().enumerate())
        .filter(|(_, call)| reached(call.to, |at| of(at).map(|call| call.to)).contains(&call.from))
        .collect();
    let mut open: VecDeque<Chain<F>> = (back.iter())
        .map(|&(at, call)| Chain {
            from: call.from,
            to: call.to,
            hands_on: call.hands_on.clone(),
            calls: vec![at],
        })
        .collect();
    // Each call that is endless alone is said, where one chain stands for all alike below.
    let mut endless: BTreeSet<usize> = (open.iter().filter(|chain| chain.is_endless()))
        .flat_map(|chain| chain.calls.iter().copied())
        .collect();
    let mut chains: BTreeMap<(F, F), Vec<Chain<F>>> = BTreeMap::new();
    let mut told = 0;
    while let Some(chain) = open.pop_front() {
        let beside = chains.entry((chain.from, chain.to)).or_default();
        if beside.iter().any(|held| held.hands_on_no_more(&chain)) {
            continue;
        }
        told += 1;
        if told > MOST_CHAINS {
            return back.into_iter().map(|(at, _)| at).collect();
        }
        beside.retain(|held| !chain.hands_on_no_more(held));
        let after = back.iter().filter(|(_, call)| call.from == chain.to);
        open.extend(after.map(|&(at, call)| chain.then(at, call)));
        beside.push(chain);
    }
    let left = chains.into_values().flatten().filter(Chain::is_endless);
    endless.extend(left.flat_map(|chain| chain.calls));
    endless
}

/// The shortest way that the call at `at` comes back by, through the calls of `among`: each
/// function on it, from the one that makes the call.
pub(crate) fn circle<F: Copy + Ord>(
    calls: &[Call<F>],
    among: &BTreeSet<usize>,
    at: usize,
) -> Vec<F> {
    let Call {
        from: start, to, ..
    } = calls[at];
    let mut before = BTreeMap::from([(to, start)]);
    let mut open = VecDeque::from([to]);
    while let Some(one) = open.pop_front().filter(|_| !before.contains_key(&start)) {
        for next in among.iter().map(|&at| &calls[at]) {
            if next.from == one && !before.contains_key(&next.to) {
                before.insert(next.to, one);
                open.push_back(next.to);
            }
        }
    }
    let mut circle = vec![start];
    let mut one = before.get(&start).copied().filter(|one| *one != start);
    while let Some(next) = one {
        circle.insert(1, next);
        one = before.get(&next).copied().filter(|one| *one != start);
    }
    circle
}

#[cfg(test)]
mod tests {
    use super::Held::{Less, Same};
    use super::{Call, HandsOn, endless};

    fn call(from: usize, to: usize, hands_on: HandsOn) -> Call<usize> {
        Call { from, to, hands_on }
    }

    #[test]
    fn calls_end_where_each_endless_chain_of_them_would_shrink_a_value() {
        let distance = [
            call(0, 0, HandsOn::from([((0, 0), Less), ((1, 1), Less)])),
            call(0, 0, HandsOn::from([((0, 0), Less), ((1, 1), Same)])),
            call(0, 0, HandsOn::from([((0, 0), Same), ((1, 1), Less)])),
        ];
        assert!(endless(&distance).is_empty());
        let swapped = [call(0, 0, HandsOn::from([((0, 1), Less), ((1, 0), Same)]))];
        assert!(endless(&swapped).is_empty());
        let through_another = [
            call(0, 1, HandsOn::from([((0, 0), Same)])),
            call(1, 0, HandsOn::from([((0, 0), Less)])),
        ];
        assert!(endless(&through_another).is_empty());
    }

    #[test]
    fn a_chain_that_shrinks_no_value_is_told_by_its_calls() {
        let one_grows = [
            call(0, 0, HandsOn::from([((0, 0), Less)])),
            call(0, 0, HandsOn::from([((0, 0), Same)])),
        ];
        assert_eq!(endless(&one_grows), [1].into());
        let alike = [call(0, 0, HandsOn::new()), call(0, 0, HandsOn::new())];
        assert_eq!(endless(&alike), [0, 1].into());
        // Each shrinks one value and lets the other grow, so together they need not end.
        let in_turn = [
            call(0, 0, HandsOn::from([((0, 0), Less)])),
            call(0, 0, HandsOn::from([((1, 1), Less)])),
        ];
        assert_eq!(endless(&in_turn), [0, 1].into());
        let beside = [
            call(0, 1, HandsOn::new()),
            call(1, 1, HandsOn::from([((0, 0), Less)])),
        ];
        assert!(endless(&beside).is_empty());
    }
}
