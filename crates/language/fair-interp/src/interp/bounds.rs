//! Where what is stated of a call starts or stops to hold as one int the call takes grows.
//! Each comparison sets two sides equal at a few places alone and holds, or not, all the
//! way between two of them. So some int meets it just where one next to such a place does.

use std::collections::BTreeSet;

use fair_lang_base::Rational;
use fair_names::symbols::{Callable, RuleId};
use fair_terms::{Arith, Form, LocalRef, MemberIn, Operation, TermRef};

use crate::eval::Eval;

use super::handles::Why;
use super::interpreted::Interpreted;
use super::laws::PromisedCall;
use super::session::{Keeps, LocalBound, Meant, Opens, Session};
use super::sorts::Shape;
use super::suits::{UNREAD, stated_over};
use super::theory::World;

/// A part of the ints: from one place on, up to one, both, or all of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub(super) struct Part {
    /// The number of the place that is its least int.
    pub(super) from: Option<usize>,
    /// That of the place that is its greatest.
    pub(super) to: Option<usize>,
}

/// The ints next to each place where a comparison may start or stop to hold.
pub(super) struct Places<'m> {
    /// Those that are the same at every call, the least first.
    numbers: Vec<i128>,
    /// Those that the other inputs of the call set.
    level: Vec<Level<'m>>,
}

/// The int, or the one `by` above it, at which both sides of a comparison come level.
#[derive(Clone)]
struct Level<'m> {
    sides: [TermRef<'m>; 2],
    /// The locals the inputs are in the sides.
    params: Box<[LocalRef<'m>]>,
    /// How much the first side gains on the second from one int to the next.
    gains: Rational,
    by: i8,
}

/// A number as a sum of powers of the int asked about: what each power is taken times, the
/// zeroth first, none where the other inputs set that.
type Powers = Vec<Option<Rational>>;

impl<'m> Places<'m> {
    /// Those of what the contract of `of`, the rules `rules` of the design and the types of
    /// what either is stated over say of the input `nth` of a call of `of`.
    pub(super) fn of(
        within: &'m Interpreted,
        (of, nth): (Callable, usize),
        rules: impl Iterator<Item = RuleId>,
    ) -> Places<'m> {
        let (mut numbers, mut level) = (BTreeSet::new(), Vec::new());
        for one in stated_over(within.model(), (of, nth), rules) {
            let terms = one.terms.iter().flat_map(|term| term.descendants());
            for sides in terms.flat_map(compared) {
                let Some(gap) = gap(within, sides, (&one.params, one.input)) else {
                    continue;
                };
                if let Some(gap) = gap.iter().copied().collect::<Option<Vec<_>>>() {
                    let turns = turns(&gap).unwrap_or_default();
                    numbers.extend(turns.into_iter().flat_map(|turn| [turn - 1, turn]));
                } else if let [_, Some(gains)] = gap[..] {
                    level.extend([-1, 0, 1].map(|by| Level {
                        sides,
                        params: one.params.clone(),
                        gains,
                        by,
                    }));
                } else {
                    // What the other inputs are taken times is gone at this one.
                    numbers.insert(0);
                }
            }
        }
        Places {
            numbers: numbers.into_iter().collect(),
            level,
        }
    }

    /// Each part of the ints that no comparison changes within, where the numbers alone set
    /// its ends, and from and up to each place that the other inputs set.
    pub(super) fn parts(&self) -> Vec<Part> {
        let known = self.numbers.len();
        let mut parts = Vec::new();
        for next in 0..=known {
            let part = Part {
                from: next.checked_sub(1),
                to: (next < known).then_some(next),
            };
            if part != Part::default() {
                parts.push(part);
            }
        }
        for place in known..known + self.level.len() {
            let (from, to) = (Some(place), Some(place));
            parts.extend([Part { from, to: None }, Part { from: None, to }]);
        }
        parts
    }

    /// The ends of `part` that are the same at every call, where the next part may go on.
    pub(super) fn joints(&self, part: Part) -> impl Iterator<Item = usize> {
        let ends = [part.from, part.to].into_iter().flatten();
        ends.filter(|end| *end < self.numbers.len())
    }

    /// Each place that may lie in `part`.
    pub(super) fn of_part(&self, part: Part) -> impl Iterator<Item = usize> {
        let known = self.numbers.len();
        let least = part.from.filter(|from| *from < known).unwrap_or(0);
        let most = part.to.filter(|to| *to < known).map_or(known, |to| to + 1);
        (least..most).chain(known..known + self.level.len())
    }
}

/// The two sides of each comparison that `term` is.
fn compared(term: TermRef<'_>) -> Vec<[TermRef<'_>; 2]> {
    match term.form() {
        Form::Op(Operation::Equal(_, _, sides) | Operation::Order(_, _, sides)) => vec![sides],
        Form::Op(Operation::Member { elem, of, .. }) => match of {
            MemberIn::Range(of) => vec![[elem, of.low], [elem, of.high]],
            MemberIn::Collection(of, _) => match of.same_value().form() {
                Form::Op(Operation::Set(items) | Operation::List(items)) => {
                    items.iter().map(|item| [elem, *item]).collect()
                }
                _ => Vec::new(),
            },
            MemberIn::Type(..) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The first side less the second, none where that does not turn on `input`, or on more than
/// it and the other `params`.
fn gap<'m>(
    within: &'m Interpreted,
    [first, second]: [TermRef<'m>; 2],
    by: (&[LocalRef<'m>], LocalRef<'m>),
) -> Option<Powers> {
    let (first, second) = (powers(within, first, by)?, powers(within, second, by)?);
    let mut gap = sum(&first, &times(&second, &[Some((-1).into())])?)?;
    while gap.last() == Some(&Some(0.into())) {
        gap.pop();
    }
    (gap.len() > 1).then_some(gap)
}

/// `term` as powers of `input`, which is among `params`.
fn powers<'m>(
    within: &'m Interpreted,
    term: TermRef<'m>,
    (params, input): (&[LocalRef<'m>], LocalRef<'m>),
) -> Option<Powers> {
    let term = term.same_value();
    let reads = term.reads_locals()?;
    if !reads.contains(&input) {
        let is_known = !term.reads_state()
            && !term.rests_on_facts()
            && reads.iter().all(|read| params.contains(read))
            && within.model().open_reads([term]).is_empty();
        if !is_known {
            return None;
        }
        if reads.is_empty() {
            let value = Eval::over(within).value_with(term, &()).ok()?;
            return Some(vec![Some(value.as_num()?)]);
        }
        return Some(vec![None]);
    }
    let of = |term| powers(within, term, (params, input));
    match term.form() {
        Form::Local(_) => Some(vec![Some(0.into()), Some(1.into())]),
        Form::Op(Operation::Neg(_, one)) => times(&of(one)?, &[Some((-1).into())]),
        Form::Op(Operation::Arith(op, _, [a, b])) => {
            let (a, b) = (of(a)?, of(b)?);
            match op {
                Arith::Add => sum(&a, &b),
                Arith::Sub => sum(&a, &times(&b, &[Some((-1).into())])?),
                Arith::Mul => times(&a, &b),
                Arith::Div => {
                    let [Some(by)] = b[..] else {
                        return None;
                    };
                    times(&a, &[Some(Rational::from(1).checked_div(by).ok()?)])
                }
            }
        }
        _ => None,
    }
}

/// `a + b`, none where a number is out of range.
fn sum(a: &[Option<Rational>], b: &[Option<Rational>]) -> Option<Powers> {
    let zero = Some(0.into());
    (0..a.len().max(b.len()))
        .map(|at| {
            let (a, b) = (a.get(at).unwrap_or(&zero), b.get(at).unwrap_or(&zero));
            Some(match (a, b) {
                (Some(a), Some(b)) => Some(a.checked_add(*b).ok()?),
                _ => None,
            })
        })
        .collect()
}

/// `a × b`, none where a number is out of range.
fn times(a: &[Option<Rational>], b: &[Option<Rational>]) -> Option<Powers> {
    let zero = Some(0.into());
    let mut all = vec![zero; a.len() + b.len() - 1];
    for (i, a) in a.iter().enumerate() {
        for (j, b) in b.iter().enumerate() {
            let one = match (a, b) {
                (Some(a), Some(b)) => Some(a.checked_mul(*b).ok()?),
                _ if *a == zero || *b == zero => zero,
                _ => None,
            };
            let had = &mut all[i + j];
            *had = sum(&[*had], &[one])?.pop()?;
        }
    }
    Some(all)
}

/// Each int at which the sum of powers `of` has another sign than at the int before, the
/// least first: none where a number is out of range.
fn turns(of: &[Rational]) -> Option<Vec<i128>> {
    let [first, .., last] = of else {
        return Some(Vec::new());
    };
    let sign = |at: i128| {
        let mut all = Rational::from(0);
        for by in of.iter().rev() {
            all = all.checked_mul(at.into()).ok()?.checked_add(*by).ok()?;
        }
        Some(all.cmp(&0.into()))
    };
    // No sum of powers is zero further out than this.
    let mut most = first.checked_div(*last).ok()?.abs().ok()?;
    for by in of {
        most = most.max(by.checked_div(*last).ok()?.abs().ok()?);
    }
    let most = most.ceil().checked_add(1)?;
    let mut slope = Vec::with_capacity(of.len() - 1);
    for (power, by) in (0..).zip(of).skip(1) {
        slope.push(by.checked_mul(Rational::from(power)).ok()?);
    }
    let mut found = Vec::new();
    let mut low = most.checked_neg()?;
    // It goes one way from each turn of its slope to the next.
    for next in turns(&slope)?.into_iter().chain([most.checked_add(1)?]) {
        while sign(low)? != sign(next - 1)? {
            let (own, mut high) = (sign(low)?, next - 1);
            while high - low > 1 {
                let mid = low + (high - low) / 2;
                if sign(mid)? == own {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            found.push(high);
            low = high;
        }
        if sign(next)? != sign(next - 1)? {
            found.push(next);
        }
        low = next;
    }
    Some(found)
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The int that the place `nth` of `places` is for a call of `call` at `args`, of which
    /// `asked` is the one asked about.
    pub(super) fn placed(
        &mut self,
        (places, nth): (&Places<'m>, usize),
        (call, asked): (&PromisedCall, usize),
        args: &[W::Value],
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let int = w.int_sort();
        if let Some(number) = places.numbers.get(nth) {
            return Ok(w.number((*number).into(), &int));
        }
        let place = nth.checked_sub(places.numbers.len());
        let place = place.and_then(|nth| places.level.get(nth));
        let Level {
            sides,
            params,
            gains,
            by,
        } = place.ok_or(UNREAD)?;
        let mut bound = Vec::with_capacity(params.len());
        for (at, (local, value)) in params.iter().zip(args).enumerate() {
            let ty = *call.takes.get(at).ok_or(UNREAD)?;
            // Read as any int, since this one need not be of the type of the input.
            let (ty, value) = if at == asked {
                let ty = self.model.signed().types().unrefined(self.resolved(ty));
                (ty, w.number(0.into(), &int))
            } else {
                (ty, value.clone())
            };
            bound.push((*local, LocalBound::Value(Meant::answer(value, ty, w)?)));
        }
        let head = self.head().under(Opens::Law);
        let bound = bound.into_iter().collect();
        let [first, second] = *sides;
        let is_whole = matches!(*self.shape(first.ty())?, Shape::Int);
        let read = self.within((head, bound), Keeps::Reads, first.at(), w, |s, w| {
            let (first, second) = (s.meant(first, w)?, s.meant(second, w)?);
            Ok::<_, Why>((s.value(first, w)?, s.value(second, w)?))
        });
        let (first, second) = read?;
        let level = if is_whole && *gains == 1.into() {
            w.sub(second, first, &int)
        } else if is_whole && *gains == (-1).into() {
            w.sub(first, second, &int)
        } else {
            let ratio = w.ratio_sort();
            let behind = if is_whole {
                let behind = w.sub(second, first, &int);
                w.inject(behind, &int, &ratio)
            } else {
                w.sub(second, first, &ratio)
            };
            let each = Rational::from(1).checked_div(*gains).map_err(|_| UNREAD)?;
            let each = w.number(each, &ratio);
            let steps = w.mul(behind, each, &ratio);
            w.whole_part(steps, &ratio, &int)
        };
        let by = w.number(i128::from(*by).into(), &int);
        Ok(w.add(level, by, &int))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_of_powers_turns_where_its_sign_does() {
        for of in [
            &[-8, 1][..],
            &[8, -3],
            &[-50, 0, 1],
            &[120, -22, 1],
            &[121, -22, 1],
            &[0, 0, 0, 1],
            &[6, -7, 0, 1],
            &[-1, 0, 0, 0, 2],
            &[5],
            &[7, 0, 3],
        ] {
            let sign = |at: i128| {
                let all = of.iter().rev().fold(0, |all, by| all * at + by);
                i128::signum(all)
            };
            let told: Vec<i128> = (-200..200).filter(|at| sign(*at) != sign(at - 1)).collect();
            let by: Vec<Rational> = of.iter().map(|by| Rational::from(*by)).collect();
            assert_eq!(turns(&by), Some(told), "{of:?}");
        }
    }
}
