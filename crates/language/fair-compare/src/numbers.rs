//! Numbers by how far each is from another: which of what a candidate says
//! of them cannot hold at once, and which are one number whatever they are.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use batsat::Lit;
use fair_lang_base::Rational;

use crate::values::Val;

fn nought() -> Rational {
    Rational::from(0)
}

/// The number another is measured from, none for nought.
pub(crate) type Base = Option<Val>;

/// A number, by how far above another it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Place {
    pub(crate) from: Base,
    pub(crate) above: Rational,
}

impl Place {
    /// `value`, measured from itself.
    pub(crate) fn itself(value: Val) -> Place {
        Place {
            from: Some(value),
            above: nought(),
        }
    }

    pub(crate) const fn number(above: Rational) -> Place {
        Place { from: None, above }
    }

    /// This and `other` added, where one is a number.
    pub(crate) fn plus(self, other: Place) -> Option<Place> {
        let above = self.above.checked_add(other.above).ok()?;
        match (self.from, other.from) {
            (from, None) | (None, from) => Some(Place { from, above }),
            (Some(_), Some(_)) => None,
        }
    }

    /// `other` taken from this, where the two are measured alike or `other`
    /// is a number.
    pub(crate) fn less(self, other: Place) -> Option<Place> {
        let above = self.above.checked_sub(other.above).ok()?;
        match other.from {
            None => Some(Place { above, ..self }),
            from if from == self.from => Some(Place::number(above)),
            Some(_) => None,
        }
    }
}

/// The most a number may be: `most`, or anything under it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Most {
    most: Rational,
    /// How many times it is under a bound it does not reach.
    under: u32,
}

impl Most {
    fn plus(self, other: Most) -> Option<Most> {
        Some(Most {
            most: self.most.checked_add(other.most).ok()?,
            under: self.under.checked_add(other.under)?,
        })
    }

    fn is_below(self, other: Most) -> bool {
        self.most < other.most || self.most == other.most && self.under > other.under
    }
}

/// What is said of `left - right`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Said {
    Just(Rational),
    AtMost(Most),
}

/// What two numbers may be said to be of one another.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Gap {
    left: Base,
    right: Base,
    said: Said,
    /// Whether both are whole.
    whole: bool,
}

/// A gap, or what is known of it whatever the numbers are.
#[derive(Clone, Copy)]
pub(crate) enum Read {
    Known(bool),
    /// The gap, or where false that it does not hold.
    Gap(Gap, bool),
    /// It is past the numbers that are read.
    Unread,
}

impl Gap {
    /// That `a` and `b` are one number.
    pub(crate) fn same(a: Place, b: Place, is_whole: impl Fn(Base) -> bool) -> Read {
        let Ok(by) = b.above.checked_sub(a.above) else {
            return Read::Unread;
        };
        if a.from == b.from {
            return Read::Known(by == nought());
        }
        let whole = is_whole(a.from) && is_whole(b.from);
        if whole && by.as_int().is_none() {
            return Read::Known(false);
        }
        let ((left, right), by) = if a.from < b.from {
            ((a.from, b.from), by)
        } else {
            let Ok(by) = by.checked_neg() else {
                return Read::Unread;
            };
            ((b.from, a.from), by)
        };
        let said = Said::Just(by);
        Read::Gap(
            Gap {
                left,
                right,
                said,
                whole,
            },
            true,
        )
    }

    /// That `a` is under `b`.
    pub(crate) fn under(a: Place, b: Place, is_whole: impl Fn(Base) -> bool) -> Read {
        let Ok(by) = b.above.checked_sub(a.above) else {
            return Read::Unread;
        };
        if a.from == b.from {
            return Read::Known(by > nought());
        }
        let gap = Gap {
            left: a.from,
            right: b.from,
            said: Said::AtMost(Most { most: by, under: 1 }),
            whole: is_whole(a.from) && is_whole(b.from),
        };
        let found = if a.from < b.from {
            gap.rounded().map(|gap| Read::Gap(gap, true))
        } else {
            // The other way round, it is a bound that fails.
            gap.rounded()
                .and_then(Gap::failed)
                .map(|gap| Read::Gap(gap, false))
        };
        found.unwrap_or(Read::Unread)
    }

    /// This, with a bound on whole numbers one they can reach.
    fn rounded(self) -> Option<Gap> {
        let Said::AtMost(Most { most, under }) = self.said else {
            return Some(self);
        };
        if !self.whole {
            return Some(self);
        }
        let most = match most.as_int() {
            Some(most) if under > 0 => most.checked_sub(1)?,
            Some(most) => most,
            None => most.floor(),
        };
        let most = Rational::from(most);
        Some(Gap {
            said: Said::AtMost(Most { most, under: 0 }),
            ..self
        })
    }

    /// The bound that holds where this one fails.
    fn failed(self) -> Option<Gap> {
        let Said::AtMost(Most { most, under }) = self.said else {
            return None;
        };
        let most = Most {
            most: most.checked_neg().ok()?,
            under: u32::from(under == 0),
        };
        Gap {
            left: self.right,
            right: self.left,
            said: Said::AtMost(most),
            whole: self.whole,
        }
        .rounded()
    }

    /// The bound this is, which holds where `why` does.
    pub(crate) fn bound(self, why: Lit) -> Option<Edge> {
        match self.said {
            Said::AtMost(most) => Some(Edge {
                left: self.left,
                right: self.right,
                most,
                why,
            }),
            Said::Just(_) => None,
        }
    }

    /// The bounds this says where it holds, and where it does not.
    fn edges(self, lit: Lit, holds: bool) -> Vec<Edge> {
        match self.said {
            Said::AtMost(_) if holds => self.bound(lit).into_iter().collect(),
            Said::AtMost(_) => (self.failed())
                .and_then(|gap| gap.bound(!lit))
                .into_iter()
                .collect(),
            Said::Just(by) if holds => {
                let at_most = |left, right, most| Edge {
                    left,
                    right,
                    most: Most { most, under: 0 },
                    why: lit,
                };
                let back = by.checked_neg().ok();
                std::iter::once(at_most(self.left, self.right, by))
                    .chain(back.map(|back| at_most(self.right, self.left, back)))
                    .collect()
            }
            Said::Just(_) => Vec::new(),
        }
    }

    /// The two bounds one of which holds where the numbers are not just this
    /// far apart.
    pub(crate) fn sides(self) -> Option<[Gap; 2]> {
        let Said::Just(by) = self.said else {
            return None;
        };
        let under = |left, right, most| {
            Gap {
                left,
                right,
                said: Said::AtMost(Most { most, under: 1 }),
                whole: self.whole,
            }
            .rounded()
        };
        let back = by.checked_neg().ok()?;
        Some([
            under(self.left, self.right, by)?,
            under(self.right, self.left, back)?,
        ])
    }

    /// The gap a literal is made for, and whether it holds where this does.
    pub(crate) fn as_kept(self) -> Option<(Gap, bool)> {
        if self.left < self.right {
            return Some((self, true));
        }
        self.failed().map(|gap| (gap, false))
    }
}

/// That `left - right` is at most `most`, where `why` holds.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    left: Base,
    right: Base,
    most: Most,
    pub(crate) why: Lit,
}

impl Edge {
    /// The bound that follows from this one and `next`, which starts where
    /// this one ends. None where it is past the numbers that are read.
    pub(crate) fn then(self, next: Edge, is_whole: impl Fn(Base) -> bool) -> Option<Gap> {
        let Most { most, under } = self.most.plus(next.most)?;
        Gap {
            left: self.left,
            right: next.right,
            said: Said::AtMost(Most {
                most,
                under: under.min(1),
            }),
            whole: is_whole(self.left) && is_whole(next.right),
        }
        .rounded()
    }
}

/// What a candidate says of numbers that cannot hold. The bounds of each line
/// start where the one before ends.
pub(crate) enum Clash {
    /// The bounds come round to where they start and add up to less than
    /// nothing.
    Circle(Vec<Edge>),
    /// The two lines put two numbers just as far apart as the literal says.
    Apart([Vec<Edge>; 2], Lit),
}

/// The gaps of a reading, each with its literal.
#[derive(Default)]
pub(crate) struct Numbers {
    each: Vec<(Gap, Lit)>,
    at: HashMap<Gap, Lit>,
    /// The gaps whose two sides were told apart.
    told: HashSet<Gap>,
}

impl Numbers {
    /// The literal that says `gap`, which `open` makes where it is new.
    pub(crate) fn lit(&mut self, gap: Gap, open: impl FnOnce() -> Lit) -> Lit {
        *self.at.entry(gap).or_insert_with(|| {
            let lit = open();
            self.each.push((gap, lit));
            lit
        })
    }

    /// What the candidate that says `said` of each literal, none of one it
    /// does not rest on, makes of the numbers.
    ///
    /// # Errors
    /// What it says that cannot hold of any numbers.
    pub(crate) fn sums(&self, said: impl Fn(Lit) -> Option<bool>) -> Result<Sums, Vec<Clash>> {
        let edges: Vec<Edge> = (self.each.iter())
            .filter_map(|(gap, lit)| Some(gap.edges(*lit, said(*lit)?)))
            .flatten()
            .collect();
        let sums = Sums::of(&edges)?;
        let mut clashes = Vec::new();
        for (gap, lit) in &self.each {
            let Said::Just(by) = gap.said else {
                continue;
            };
            let (left, right) = (sums.place(gap.left), sums.place(gap.right));
            let is_one =
                left.from == right.from && left.above.checked_sub(right.above).ok() == Some(by);
            if is_one && said(*lit) == Some(false) {
                let lines = [
                    sums.line(gap.left, gap.right),
                    sums.line(gap.right, gap.left),
                ];
                clashes.push(Clash::Apart(lines, *lit));
            }
        }
        if clashes.is_empty() {
            Ok(sums)
        } else {
            Err(clashes)
        }
    }

    /// The whole numbers the candidate says are not just so far apart, where
    /// `sums` puts them so, each told once.
    pub(crate) fn untold(
        &mut self,
        sums: &Sums,
        said: impl Fn(Lit) -> Option<bool>,
    ) -> Vec<(Gap, Lit)> {
        let told = &mut self.told;
        let is_so = |gap: &Gap| {
            let Said::Just(by) = gap.said else {
                return false;
            };
            let apart = (sums.at.get(&gap.left)).zip(sums.at.get(&gap.right));
            gap.whole && apart.is_some_and(|(l, r)| l.most.checked_sub(r.most).ok() == Some(by))
        };
        (self.each.iter().copied())
            .filter(|(gap, lit)| is_so(gap) && said(*lit) == Some(false) && told.insert(*gap))
            .collect()
    }
}

/// What the gaps a candidate takes come to.
#[derive(Default)]
pub(crate) struct Sums {
    /// Numbers that meet them all.
    at: BTreeMap<Base, Most>,
    /// For each number one of a group of which each is just so far from any
    /// other, the one the group is measured from.
    first: HashMap<Base, Base>,
    /// For each number, the gaps with nothing to spare that bound another by
    /// it.
    tight: HashMap<Base, Vec<Edge>>,
}

impl Sums {
    /// # Errors
    /// Each circle of gaps found that cannot all hold.
    fn of(edges: &[Edge]) -> Result<Sums, Vec<Clash>> {
        let numbers: BTreeSet<Base> = (edges.iter())
            .flat_map(|edge| [edge.left, edge.right])
            .collect();
        let numbers: Vec<Base> = numbers.into_iter().collect();
        let place: HashMap<Base, usize> = (numbers.iter().enumerate())
            .map(|(nth, base)| (*base, nth))
            .collect();
        let ends: Vec<(usize, usize)> = (edges.iter())
            .map(|edge| (place[&edge.left], place[&edge.right]))
            .collect();
        let start = Most {
            most: nought(),
            under: 0,
        };
        let mut most = vec![start; numbers.len()];
        // For each number the gap that last moved it.
        let mut moved_by: Vec<Option<usize>> = vec![None; numbers.len()];
        for _ in 0..=numbers.len() {
            let mut moved = false;
            for (nth, (edge, (left, right))) in edges.iter().zip(&ends).enumerate() {
                if let Some(to) = most[*right].plus(edge.most)
                    && to.is_below(most[*left])
                {
                    most[*left] = to;
                    moved_by[*left] = Some(nth);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
            let circles = circles(edges, &ends, &moved_by);
            if !circles.is_empty() {
                return Err(circles);
            }
        }
        let at: BTreeMap<Base, Most> = numbers.into_iter().zip(most).collect();
        let mut tight: HashMap<Base, Vec<Edge>> = HashMap::new();
        let mut back: HashMap<Base, Vec<Base>> = HashMap::new();
        for edge in edges {
            if at[&edge.right].plus(edge.most) == Some(at[&edge.left]) {
                tight.entry(edge.right).or_default().push(*edge);
                back.entry(edge.left).or_default().push(edge.right);
            }
        }
        let first = groups(at.keys().copied(), &tight, &back);
        Ok(Sums { at, first, tight })
    }

    /// `number`, measured from the first of its group.
    pub(crate) fn place(&self, number: Base) -> Place {
        let itself = Place {
            from: number,
            above: nought(),
        };
        let above = |first: &Base| {
            let above = self
                .at
                .get(&number)?
                .most
                .checked_sub(self.at.get(first)?.most);
            Some(Place {
                from: *first,
                above: above.ok()?,
            })
        };
        self.first.get(&number).and_then(above).unwrap_or(itself)
    }

    /// The bounds by which `left` is as far from `right`, one of its group, as
    /// it is.
    fn line(&self, left: Base, right: Base) -> Vec<Edge> {
        let group = self.first.get(&right);
        let mut by: HashMap<Base, Edge> = HashMap::new();
        let mut todo = VecDeque::from([right]);
        while let Some(at) = todo.pop_front() {
            for edge in self.tight.get(&at).into_iter().flatten() {
                let next = edge.left;
                if next != right && self.first.get(&next) == group && !by.contains_key(&next) {
                    by.insert(next, *edge);
                    todo.push_back(next);
                }
            }
        }
        let mut line = Vec::new();
        let mut at = left;
        while let Some(edge) = by.get(&at) {
            line.push(*edge);
            at = edge.right;
        }
        line
    }
}

/// Each circle that following `moved_by` back from number to number comes
/// round to: the gaps round it add up to less than nothing.
fn circles(edges: &[Edge], ends: &[(usize, usize)], moved_by: &[Option<usize>]) -> Vec<Clash> {
    let mut found = Vec::new();
    // By which walk each number was passed.
    let mut passed: Vec<Option<usize>> = vec![None; moved_by.len()];
    for walk in 0..moved_by.len() {
        let mut at = walk;
        while passed[at].is_none() {
            passed[at] = Some(walk);
            let Some(edge) = moved_by[at] else {
                break;
            };
            at = ends[edge].1;
        }
        if passed[at] != Some(walk) || moved_by[at].is_none() {
            continue;
        }
        let first = at;
        let mut circle = Vec::new();
        while let Some(edge) = moved_by[at] {
            circle.push(edges[edge]);
            at = ends[edge].1;
            if at == first {
                break;
            }
        }
        // What follows round it is said of its least number, so that circles
        // that share numbers share what is said of them.
        let least = (0..circle.len()).min_by_key(|nth| circle[*nth].left);
        circle.rotate_left(least.unwrap_or(0));
        found.push(Clash::Circle(circle));
    }
    found
}

/// For each of `numbers` the first of those that `tight` leads to and back
/// from.
fn groups(
    numbers: impl Iterator<Item = Base>,
    tight: &HashMap<Base, Vec<Edge>>,
    back: &HashMap<Base, Vec<Base>>,
) -> HashMap<Base, Base> {
    let mut left = Vec::new();
    let mut seen = HashSet::new();
    for number in numbers {
        if !seen.insert(number) {
            continue;
        }
        let mut walk = vec![(number, 0)];
        while let Some((at, nth)) = walk.pop() {
            let Some(edge) = tight.get(&at).and_then(|next| next.get(nth)) else {
                left.push(at);
                continue;
            };
            walk.push((at, nth + 1));
            if seen.insert(edge.left) {
                walk.push((edge.left, 0));
            }
        }
    }
    let mut first = HashMap::new();
    for number in left.into_iter().rev() {
        let mut todo = vec![number];
        while let Some(at) = todo.pop() {
            if let std::collections::hash_map::Entry::Vacant(slot) = first.entry(at) {
                slot.insert(number);
                todo.extend(back.get(&at).into_iter().flatten());
            }
        }
    }
    first
}
