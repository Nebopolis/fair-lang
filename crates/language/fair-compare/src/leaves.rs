//! Values that are only compared: which a candidate takes as one.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use batsat::Lit;

use crate::values::{SortId, Val};

/// The most clauses one candidate is ruled out by.
const CLAUSES: usize = 256;

/// The pairs of leaves compared, each with the literal that they are one.
#[derive(Default)]
pub(crate) struct Leaves {
    each: BTreeMap<SortId, Vec<(Val, Val, Lit)>>,
}

/// For each leaf a candidate takes as one with another, the first of them.
pub(crate) type Groups = HashMap<Val, Val>;

/// How each leaf of a group was come to: from this one, by this literal,
/// none for its first.
type Ways = HashMap<Val, Option<(Val, Lit)>>;

impl Leaves {
    pub(crate) fn compare(&mut self, sort: SortId, a: Val, b: Val, same: Lit) {
        self.each.entry(sort).or_default().push((a, b, same));
    }

    /// The groups of the candidate that says `said` of each literal, none of
    /// one it does not rest on.
    ///
    /// # Errors
    /// Clauses that hold of whatever is one, none of which the candidate
    /// meets: it takes two leaves of a group as two, or two that `is_written`
    /// as one.
    pub(crate) fn groups(
        &self,
        said: impl Fn(Lit) -> Option<bool>,
        is_written: impl Fn(Val) -> bool,
    ) -> Result<Groups, Vec<Vec<Lit>>> {
        let mut groups = Groups::new();
        let mut clauses: Vec<Vec<Lit>> = Vec::new();
        for pairs in self.each.values() {
            let mut next: BTreeMap<Val, Vec<(Val, Lit)>> = BTreeMap::new();
            for (a, b, same) in pairs.iter().filter(|(.., same)| said(*same) == Some(true)) {
                next.entry(*a).or_default().push((*b, *same));
                next.entry(*b).or_default().push((*a, *same));
            }
            let mut ways = Ways::new();
            for first in next.keys() {
                if ways.contains_key(first) {
                    continue;
                }
                ways.insert(*first, None);
                let mut line = VecDeque::from([*first]);
                let mut written = None;
                while let Some(at) = line.pop_front() {
                    groups.insert(at, *first);
                    if is_written(at) {
                        match written {
                            None => written = Some(at),
                            Some(other) => clauses.push(apart(&ways, at, other)),
                        }
                    }
                    for (to, same) in next.get(&at).into_iter().flatten() {
                        if !ways.contains_key(to) {
                            ways.insert(*to, Some((at, *same)));
                            line.push_back(*to);
                        }
                    }
                }
            }
            for (a, b, same) in pairs.iter().filter(|(.., same)| said(*same) == Some(false)) {
                if groups.contains_key(a) && groups.get(a) == groups.get(b) {
                    let mut clause = apart(&ways, *a, *b);
                    clause.push(*same);
                    clauses.push(clause);
                }
            }
        }
        clauses.truncate(CLAUSES);
        if clauses.is_empty() {
            Ok(groups)
        } else {
            Err(clauses)
        }
    }
}

/// That one of the literals by which `a` and `b` are in one group fails.
fn apart(ways: &Ways, a: Val, b: Val) -> Vec<Lit> {
    let back = |mut at: Val| {
        let mut all = BTreeSet::new();
        while let Some(Some((from, same))) = ways.get(&at) {
            all.insert(!*same);
            at = *from;
        }
        all
    };
    // What both ways share says nothing of the two.
    back(a).symmetric_difference(&back(b)).copied().collect()
}
