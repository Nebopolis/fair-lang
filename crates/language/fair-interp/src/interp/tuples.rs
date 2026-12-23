//! The tuples a binder over known members reads: the members of each of
//! its variables, narrowed by the conjuncts that read it and no later
//! variable, given the members of the variables before it.

use std::sync::Arc;

use fair_value::EvalValue;

use super::picks::Picks;

/// How a conjunct narrows the members of the variable at its place.
#[derive(Debug)]
pub(super) enum Narrow<C> {
    /// `v.f = e`, or `a.x = b.y` of an earlier `a`, read through the picks
    /// of `f`: the members whose field may hold the value of `by`.
    Picked { picks: Arc<Picks>, by: By },
    /// The conjunct, read of each member once for each tuple of the members
    /// of the places before it.
    Read(C),
}

/// The value a conjunct equates a member's field with.
#[derive(Debug)]
pub(super) enum By {
    /// The value of `e`, which reads no variable of the binder.
    Value(EvalValue),
    /// The value of the member at an earlier place under its own picks.
    Place(usize, Arc<Picks>),
}

/// Each tuple of `width` places over `pool` members that every narrow
/// takes, as their places, the last place varying fastest: the tuples a
/// walk of every tuple gives, less those a narrow rejects.
pub(super) struct Tuples<C> {
    pool: usize,
    width: usize,
    /// Each narrow, with the place of the variable it narrows.
    narrows: Vec<(usize, Narrow<C>)>,
    /// The members each open place may take, every one where it is none,
    /// with the next to take.
    open: Vec<(Option<Vec<usize>>, usize)>,
    tuple: Vec<usize>,
    /// Whether each conjunct read of the member at each place of `tuple` held.
    held: Vec<bool>,
    owed: usize,
}

impl<C: Copy> Tuples<C> {
    /// The walk, which owes `owed` reads of the picks its narrows read.
    pub(super) fn new(
        pool: usize,
        width: usize,
        narrows: Vec<(usize, Narrow<C>)>,
        owed: usize,
    ) -> Self {
        let mut walk = Tuples {
            pool,
            width,
            narrows,
            open: Vec::new(),
            tuple: Vec::new(),
            held: Vec::new(),
            owed,
        };
        if width > 0 {
            let first = walk.takes(0);
            walk.open.push((first, 0));
        }
        walk
    }

    /// The reads the walk owes since it was last asked: of picks the goal
    /// had not read, and one for each lookup.
    pub(super) fn owed(&mut self) -> usize {
        std::mem::take(&mut self.owed)
    }

    /// The next tuple, and whether each conjunct read of its members held.
    /// `read` gives the truth of a conjunct of the members at the places
    /// it is handed, the last the member it narrows: none where it is not
    /// known. A member a conjunct is false of is left out.
    ///
    /// # Errors
    /// The error of a read, which ends the walk.
    pub(super) fn next_tuple<E>(
        &mut self,
        mut read: impl FnMut(&[usize], C) -> Result<Option<bool>, E>,
    ) -> Result<Option<(Vec<usize>, bool)>, E> {
        loop {
            let Some((members, next)) = self.open.last_mut() else {
                return Ok(None);
            };
            let member = match members {
                Some(members) => members.get(*next).copied(),
                None => (*next < self.pool).then_some(*next),
            };
            let Some(member) = member else {
                self.open.pop();
                continue;
            };
            *next += 1;
            let depth = self.open.len() - 1;
            self.tuple.truncate(depth);
            self.held.truncate(depth);
            self.tuple.push(member);
            let Some(held) = self.read_at(depth, &mut read)? else {
                continue;
            };
            self.held.push(held);
            if self.tuple.len() == self.width {
                return Ok(Some((
                    self.tuple.clone(),
                    self.held.iter().all(|held| *held),
                )));
            }
            let takes = self.takes(self.tuple.len());
            self.open.push((takes, 0));
        }
    }

    /// Whether every conjunct read at `place` holds of the tuple so far:
    /// none where one is false of it.
    fn read_at<E>(
        &self,
        place: usize,
        read: &mut impl FnMut(&[usize], C) -> Result<Option<bool>, E>,
    ) -> Result<Option<bool>, E> {
        let mut held = true;
        for (at, narrow) in &self.narrows {
            let Narrow::Read(conjunct) = narrow else {
                continue;
            };
            if *at != place {
                continue;
            }
            match read(&self.tuple, *conjunct)? {
                Some(true) => {}
                Some(false) => return Ok(None),
                None => held = false,
            }
        }
        Ok(Some(held))
    }

    /// The members the place `place` takes, given the members of the
    /// places before it: none where no narrow leaves one out.
    fn takes(&mut self, place: usize) -> Option<Vec<usize>> {
        let mut taken: Option<Vec<usize>> = None;
        for (at, narrow) in &self.narrows {
            let Narrow::Picked { picks, by } = narrow else {
                continue;
            };
            if *at != place {
                continue;
            }
            let value = match by {
                By::Value(value) => Some(value),
                By::Place(at, by_picks) => {
                    (self.tuple.get(*at)).and_then(|member| by_picks.value(*member))
                }
            };
            let Some(value) = value else {
                continue;
            };
            self.owed += 1;
            let members = picks.members(value);
            taken = Some(match taken {
                None => members,
                Some(had) => had
                    .into_iter()
                    .filter(|one| members.binary_search(one).is_ok())
                    .collect(),
            });
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::{By, Narrow, Tuples};
    use crate::interp::picks::Picks;
    use fair_lang_base::Rational;
    use fair_value::EvalValue;
    use std::sync::Arc;

    fn num(n: i128) -> EvalValue {
        EvalValue::Num(Rational::from(n))
    }

    #[test]
    fn a_member_whose_value_does_not_settle_an_equality_is_read_at_every_value() {
        let values = vec![Some(num(1)), None, Some(num(2)), Some(num(1))];
        let narrow = Narrow::<()>::Picked {
            picks: Arc::new(Picks::of(values)),
            by: By::Value(num(1)),
        };
        let mut walk = Tuples::new(4, 1, vec![(0, narrow)], 0);
        let next = || walk.next_tuple(|_, ()| Ok::<_, ()>(None)).ok().flatten();
        let tuples: Vec<_> = std::iter::from_fn(next).collect();
        let tuples: Vec<_> = tuples.into_iter().map(|(tuple, _)| tuple).collect();
        assert_eq!(tuples, vec![vec![0], vec![1], vec![3]]);
    }
}
