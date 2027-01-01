//! Walks through collections: the abstract interpretation answering
//! `std.model.walks_of`, tracking where each collection comes from and how
//! loops nest across bodies, calls, and results.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang_base::Rational;
use fair_names::symbols::{
    AnswerId, Callable, ConstId, FnId, Group as _, Holder, MethodId, OfHolder as _, OpId, ParamId,
    Sym,
};
use fair_sema::model::declared::kind;
use fair_value::{EvalValue, NoValue};

use crate::interp::handles::{
    ArmAt, CallAt, Calling, DataShape, DeclaredData, Entity, Enumerated, Given, OpaqueSort, PartAt,
    ProvidedAt, ReadOpen, Unmeant,
};
use crate::interp::interpreted::Interpreted;
use crate::interp::session::Interpreting;
use crate::interp::theory::{
    CallBody, CoreNatives, LawBody, MemberKeys, MemberValue, Readout, Sorts, Theory, TupleHolds,
    ValueHolds, World,
};

/// One collection origin tracked during walk analysis.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Col {
    /// A field, parameter, const, or unbounded type declaration.
    Decl(Sym),
    /// The result of one call to a bodyless function, kept distinct per call
    /// while evaluating so one call's constant cap does not cap another.
    Call(Sym, u32),
}

impl Col {
    const fn sym(self) -> Sym {
        match self {
            Col::Decl(sym) | Col::Call(sym, _) => sym,
        }
    }
}

/// A set of walks: each walk is a chain of nested collections, outermost first.
/// Empty means no growing collection (constant work or constant size).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Walks(BTreeSet<Vec<Col>>);

impl Walks {
    fn one(col: Col) -> Walks {
        Walks(BTreeSet::from([vec![col]]))
    }

    fn or(&self, other: &Walks) -> Walks {
        Walks(self.0.union(&other.0).cloned().collect())
    }

    /// Walks `self` as outer loops around `inner`.
    fn nest(&self, inner: &Walks) -> Walks {
        if self.0.is_empty() {
            return inner.clone();
        }
        if inner.0.is_empty() {
            return self.clone();
        }
        let mut out = BTreeSet::new();
        for outer in &self.0 {
            for inside in &inner.0 {
                let mut joined = Vec::with_capacity(outer.len() + inside.len());
                joined.extend_from_slice(outer);
                joined.extend_from_slice(inside);
                out.insert(joined);
            }
        }
        Walks(out)
    }

    /// Substitutes every occurrence of `Col::Decl(param)` with `replacement`.
    /// An empty `replacement` (constant) drops `param` from the walk.
    fn substitute(&self, param: Sym, replacement: &Walks) -> Walks {
        let target = Col::Decl(param);
        let mut out = BTreeSet::new();
        for walk in &self.0 {
            if !walk.contains(&target) {
                out.insert(walk.clone());
                continue;
            }
            let mut partials: Vec<Vec<Col>> = vec![Vec::new()];
            for &col in walk {
                if col == target {
                    if !replacement.0.is_empty() {
                        let mut next = Vec::new();
                        for prefix in &partials {
                            for rep in &replacement.0 {
                                let mut extended = prefix.clone();
                                extended.extend_from_slice(rep);
                                next.push(extended);
                            }
                        }
                        partials = next;
                    }
                } else {
                    for prefix in &mut partials {
                        prefix.push(col);
                    }
                }
            }
            for finished in partials {
                if !finished.is_empty() {
                    out.insert(finished);
                }
            }
        }
        Walks(out)
    }

    /// Removes constant-capped collections and resolves each remaining origin to its symbol.
    fn finish(&self, capped: &BTreeSet<Col>) -> BTreeSet<Vec<Sym>> {
        let mut out = BTreeSet::new();
        for walk in &self.0 {
            let kept: Vec<Sym> = walk
                .iter()
                .copied()
                .filter(|col| !capped.contains(col))
                .map(Col::sym)
                .collect();
            if !kept.is_empty() {
                out.insert(kept);
            }
        }
        out
    }

    fn alone(&self) -> Option<Col> {
        if self.0.len() != 1 {
            return None;
        }
        let only = self.0.iter().next()?;
        (only.len() == 1).then(|| only[0])
    }
}

/// What computing a value or truth walks, plus any unknown callees or unmeant terms.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Read {
    walks: Walks,
    unknown: BTreeSet<Sym>,
    unmeant: bool,
}

impl Read {
    fn and(&self, other: &Read) -> Read {
        Read {
            walks: self.walks.or(&other.walks),
            unknown: self.unknown.union(&other.unknown).copied().collect(),
            unmeant: self.unmeant || other.unmeant,
        }
    }

    fn reading(&self, over: &Walks) -> Read {
        Read {
            walks: self.walks.or(over),
            ..self.clone()
        }
    }

    fn looped(&self, over: &Walks) -> Read {
        Read {
            walks: over.nest(&self.walks),
            ..self.clone()
        }
    }
}

/// What a value grows with, apart from the walks needed to compute it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Shape {
    /// Collections this value grows with (when a collection, scalar origin, or tuple of collections).
    size: Option<Walks>,
    /// Collections this count grows with (e.g., `length(xs)` or `count`).
    count: Option<Walks>,
    /// Whether `size` or `count` measures one collection or number directly, so a constant
    /// type refinement (`≤ N`) caps it.
    exact: bool,
    /// Constant numeric value, where known.
    number: Option<Rational>,
    /// Shape of each member, where this value is a collection.
    each: Option<Box<Shape>>,
    /// Literal member values written out (`[a, b]`), read individually in loops.
    items: Option<Vec<Walked>>,
    /// Optional presence when constructed via `ArmOf::Held` or `ArmOf::Absent`.
    held: Option<bool>,
}

impl Shape {
    fn one_of(&self) -> Shape {
        Shape {
            items: None,
            held: None,
            ..self.clone()
        }
    }

    fn within(&self) -> Shape {
        Shape {
            exact: false,
            ..self.one_of()
        }
    }

    fn unwritten(&self) -> Shape {
        Shape {
            items: None,
            ..self.clone()
        }
    }
}

/// A value in the walk domain.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Walked {
    read: Read,
    shape: Shape,
}

impl Walked {
    fn of<'a>(parts: impl IntoIterator<Item = &'a Walked>) -> Walked {
        let read = parts
            .into_iter()
            .fold(Read::default(), |sum, one| sum.and(&one.read));
        Walked {
            read,
            shape: Shape::default(),
        }
    }

    fn shaped<'a>(shape: Shape, parts: impl IntoIterator<Item = &'a Walked>) -> Walked {
        Walked {
            shape,
            ..Walked::of(parts)
        }
    }

    fn size(&self) -> Walks {
        self.shape.size.clone().unwrap_or_default()
    }

    /// What a value stands for as a count or collection size: empty for a constant number.
    fn rows(&self) -> Option<Walks> {
        if self.shape.number.is_some() {
            return Some(Walks::default());
        }
        self.shape.count.clone().or_else(|| self.shape.size.clone())
    }

    /// The single origin this value measures exactly, for constant-bound detection.
    fn exact_col(&self) -> Option<Col> {
        if !self.shape.exact {
            return None;
        }
        self.shape
            .count
            .as_ref()
            .or(self.shape.size.as_ref())
            .and_then(Walks::alone)
    }

    fn clear_read(&mut self) {
        self.read = Read::default();
        if let Some(items) = &mut self.shape.items {
            for item in items {
                item.clear_read();
            }
        }
    }
}

/// A truth in the walk domain.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Checked {
    read: Read,
    capped: BTreeSet<Col>,
    known: Option<bool>,
}

impl Checked {
    fn of<'a>(parts: impl IntoIterator<Item = &'a Read>) -> Checked {
        let read = parts
            .into_iter()
            .fold(Read::default(), |sum, one| sum.and(one));
        Checked {
            read,
            ..Checked::default()
        }
    }

    fn clear_read(&mut self) {
        self.read = Read::default();
    }
}

/// How many values a type has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Grown {
    /// A fixed number.
    Fixed,
    /// As many as this declaration.
    With(Sym),
    /// No end of them, each a list, a set or a map.
    Collections,
}

/// What a loop iterates over.
#[derive(Clone, Debug)]
pub(crate) struct Over {
    read: Read,
    size: Walks,
    each: Option<Box<Shape>>,
    items: Option<Vec<Walked>>,
}

/// Stated walks from a library's `via reads_through` function: parameter symbols in call
/// order (`None` for an interface op's receiver) and the walks the library states.
struct Stated {
    params: Vec<Option<Sym>>,
    walks: Walks,
}

/// The walk abstract domain.
pub(crate) struct WalkDomain {
    /// Stated walks from `via reads_through` functions, keyed by target symbol.
    stated: BTreeMap<Sym, Stated>,
    /// Std functions (with or without bodies) mapped to their collection parameter indices.
    std_cols: BTreeMap<Sym, Vec<usize>>,
    /// Counter for distinct call-result collections.
    calls: u32,
    /// Constant-capped const origins that hold across every body.
    standing_capped: BTreeSet<Col>,
    /// Constant-capped origins assumed while reading the current body.
    capped: BTreeSet<Col>,
    /// Callables currently open on the call stack (for recursion detection).
    open: Vec<Sym>,
    /// Symbol of the current top-level target, used only as fallback for unnamed origins.
    current: Option<Sym>,
    /// What a type with no end of values grows with: `std.core.int`.
    unbounded: Grown,
}

impl WalkDomain {
    fn stated_at(&self, of: Sym, args: &[Walked]) -> Option<Read> {
        let stated = self.stated.get(&of)?;
        let mut walks = stated.walks.clone();
        for (param, arg) in stated.params.iter().zip(args) {
            let Some(param) = *param else {
                continue;
            };
            let replacement = arg.rows().unwrap_or_default();
            walks = walks.substitute(param, &replacement);
        }
        Some(Read {
            walks,
            unknown: BTreeSet::new(),
            unmeant: false,
        })
    }

    fn members(over: &Over, vars: usize) -> Vec<Walked> {
        match &over.items {
            Some(items) if vars == 1 => items.clone(),
            Some(_) | None => vec![Walked {
                read: Read::default(),
                shape: over.each.as_deref().map_or_default(Shape::one_of),
            }],
        }
    }

    fn repeat_size(size: &Walks, vars: usize) -> Walks {
        if vars == 0 {
            return Walks::default();
        }
        (1..vars).fold(size.clone(), |acc, _| acc.nest(size))
    }

    fn either(&mut self, over: &Over, mut reads: Vec<Walked>, none: Shape) -> Box<Walked> {
        match reads.len() {
            0 => Box::new(Walked {
                read: over.read.clone(),
                shape: none,
            }),
            1 => Box::new(reads.remove(0)),
            _ => {
                let cases = reads
                    .into_iter()
                    .map(|read| (Box::new(Checked::default()), Box::new(read)))
                    .collect();
                self.choose(&Grown::Fixed, cases, false)
            }
        }
    }

    fn cap_bound(a: &Walked, b: &Walked) -> BTreeSet<Col> {
        let mut out = BTreeSet::new();
        if b.shape.number.is_some()
            && let Some(col) = a.exact_col()
        {
            out.insert(col);
        }
        out
    }

    fn joined_count(
        a: &Walked,
        b: &Walked,
        combine: impl Fn(&Walks, &Walks) -> Walks,
        const_op: impl Fn(Rational, Rational) -> Option<Rational>,
    ) -> Shape {
        if let (Some(x), Some(y)) = (a.shape.number, b.shape.number)
            && let Some(n) = const_op(x, y)
        {
            return Shape {
                number: Some(n),
                ..Shape::default()
            };
        }
        let count = match (a.rows(), b.rows()) {
            (Some(x), Some(y)) => Some(combine(&x, &y)),
            (Some(x), None) | (None, Some(x)) => Some(x),
            (None, None) => None,
        };
        Shape {
            count,
            ..Shape::default()
        }
    }
}

fn looped(over: &Over, size: &Walks, each: &Read) -> Read {
    over.read.and(&each.looped(size))
}

/// What joining two values of `sort` reads: both whole where they are collections, and
/// neither where one is of a constant size.
fn both_read(a: &Walked, b: &Walked, sort: Grown) -> Read {
    let (one, other) = (a.size(), b.size());
    let read = a.read.and(&b.read);
    if sort != Grown::Collections || one.0.is_empty() || other.0.is_empty() {
        return read;
    }
    read.reading(&one).reading(&other)
}

impl<'m> Sorts<'m> for WalkDomain {
    type Sort = Grown;
    type Family = Grown;
    type Unlaid = Grown;

    fn truth_sort(&mut self) -> Grown {
        Grown::Fixed
    }

    fn int_sort(&mut self) -> Grown {
        self.unbounded
    }

    fn ratio_sort(&mut self) -> Grown {
        self.unbounded
    }

    fn text_sort(&mut self) -> Grown {
        self.unbounded
    }

    fn list_sort(&mut self, _: &Grown) -> Grown {
        Grown::Collections
    }

    fn set_sort(&mut self, _: &Grown) -> Grown {
        Grown::Collections
    }

    fn map_sort(&mut self, _: &Grown, _: &Grown) -> Grown {
        Grown::Collections
    }

    /// A finite enum has a constant number of variants and does not grow.
    fn finite_sort(&mut self, _: Enumerated<'m>) -> Grown {
        Grown::Fixed
    }

    fn family(&mut self, data: DeclaredData<'m>, _: &[Grown]) -> Grown {
        data.declared_sym().map_or(Grown::Fixed, Grown::With)
    }

    fn define(&mut self, _: &Grown, _: DataShape<'m, Grown>) -> Result<(), Grown> {
        Ok(())
    }

    fn data_sort(&mut self, family: &Grown, _: &[Grown]) -> (Grown, Grown) {
        (*family, *family)
    }

    fn lay_out(&mut self, _: Grown, _: DataShape<'m, Grown>) {}

    fn opaque_sort(&mut self, _: OpaqueSort<'m>) -> Grown {
        self.unbounded
    }

    fn failed_sort(&mut self, _: Unmeant<'m>) -> Grown {
        Grown::Fixed
    }
}

impl<'m> Theory<'m> for WalkDomain {
    type Value = Box<Walked>;
    type Truth = Box<Checked>;

    fn answered(&self, _: &Box<Walked>) -> Readout<EvalValue> {
        Readout::Own
    }

    fn answered_truth(&self, t: &Box<Checked>) -> Readout<bool> {
        match t.known {
            Some(holds) if t.read == Read::default() => Readout::Known(holds),
            Some(_) | None => Readout::Own,
        }
    }

    fn truth_of(&mut self, holds: bool) -> Box<Checked> {
        Box::new(Checked {
            known: Some(holds),
            ..Checked::default()
        })
    }

    fn number(&mut self, n: Rational, _: &Grown) -> Box<Walked> {
        Box::new(Walked::shaped(
            Shape {
                number: Some(n),
                ..Shape::default()
            },
            [],
        ))
    }

    fn text(&mut self, _: &str, _: &Grown) -> Box<Walked> {
        Box::new(Walked::default())
    }

    fn finite(&mut self, _: &Grown, _: ArmAt<'m>) -> Box<Walked> {
        Box::new(Walked::default())
    }

    fn opaque(&mut self, _: &Grown, _: crate::interp::handles::Token<'m>) -> Box<Walked> {
        Box::new(Walked::default())
    }

    fn as_value(&mut self, t: Box<Checked>) -> Box<Walked> {
        Box::new(Walked {
            read: t.read,
            shape: Shape::default(),
        })
    }

    fn as_truth(&mut self, v: Box<Walked>) -> Box<Checked> {
        Box::new(Checked::of([&v.read]))
    }

    fn not(&mut self, a: Box<Checked>) -> Box<Checked> {
        Box::new(Checked {
            known: a.known.map(|holds| !holds),
            ..Checked::of([&a.read])
        })
    }

    fn and(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        let known = match (a.known, b.known) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        };
        Box::new(Checked {
            read: a.read.and(&b.read),
            capped: a.capped.union(&b.capped).copied().collect(),
            known,
        })
    }

    fn or(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        let known = match (a.known, b.known) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        };
        Box::new(Checked {
            read: a.read.and(&b.read),
            capped: BTreeSet::new(),
            known,
        })
    }

    fn implies(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        Box::new(Checked::of([&a.read, &b.read]))
    }

    fn iff(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        Box::new(Checked::of([&a.read, &b.read]))
    }

    /// Comparing is one step: records are compared by their fields, and a design compares
    /// two to ask whether they are the same one.
    fn equal(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Checked> {
        let mut capped = WalkDomain::cap_bound(&a, &b);
        capped.extend(WalkDomain::cap_bound(&b, &a));
        Box::new(Checked {
            capped,
            ..Checked::of([&a.read, &b.read])
        })
    }

    fn less(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Checked> {
        Box::new(Checked {
            capped: WalkDomain::cap_bound(&a, &b),
            ..Checked::of([&a.read, &b.read])
        })
    }

    fn at_most(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Checked> {
        Box::new(Checked {
            capped: WalkDomain::cap_bound(&a, &b),
            ..Checked::of([&a.read, &b.read])
        })
    }

    fn add(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Walked> {
        let shape = WalkDomain::joined_count(&a, &b, Walks::or, |x, y| x.checked_add(y).ok());
        Box::new(Walked::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn sub(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Walked> {
        let shape = if let (Some(x), Some(y)) = (a.shape.number, b.shape.number) {
            Shape {
                number: x.checked_sub(y).ok(),
                ..Shape::default()
            }
        } else {
            Shape {
                count: a.rows(),
                ..Shape::default()
            }
        };
        Box::new(Walked::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn mul(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Walked> {
        let shape = WalkDomain::joined_count(&a, &b, Walks::nest, |x, y| x.checked_mul(y).ok());
        Box::new(Walked::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn div(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Walked> {
        let shape = if let (Some(x), Some(y)) = (a.shape.number, b.shape.number) {
            Shape {
                number: x.checked_div(y).ok(),
                ..Shape::default()
            }
        } else {
            Shape {
                count: a.rows(),
                ..Shape::default()
            }
        };
        Box::new(Walked::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn neg(&mut self, a: Box<Walked>, _: &Grown) -> Box<Walked> {
        let shape = Shape {
            number: a.shape.number.and_then(|x| x.checked_neg().ok()),
            ..Shape::default()
        };
        Box::new(Walked::shaped(shape, [a.as_ref()]))
    }

    fn union(&mut self, a: Box<Walked>, b: Box<Walked>, sort: &Grown) -> Box<Walked> {
        let shape = Shape {
            size: Some(a.size().or(&b.size())),
            each: a.shape.each.clone().or_else(|| b.shape.each.clone()),
            ..Shape::default()
        };
        Box::new(Walked {
            read: both_read(&a, &b, *sort),
            shape,
        })
    }

    fn inter(&mut self, a: Box<Walked>, b: Box<Walked>, sort: &Grown) -> Box<Walked> {
        Box::new(Walked {
            read: both_read(&a, &b, *sort),
            shape: a.shape.within(),
        })
    }

    fn without(&mut self, a: Box<Walked>, b: Box<Walked>, sort: &Grown) -> Box<Walked> {
        self.inter(a, b, sort)
    }

    fn concat(&mut self, a: Box<Walked>, b: Box<Walked>, sort: &Grown) -> Box<Walked> {
        self.union(a, b, sort)
    }

    fn subset(&mut self, a: Box<Walked>, b: Box<Walked>, _: &Grown) -> Box<Checked> {
        let read = a.read.and(&b.read).reading(&a.size()).reading(&b.size());
        Box::new(Checked::of([&read]))
    }

    fn member(&mut self, v: Box<Walked>, of: Box<Walked>, _: &Grown) -> Box<Checked> {
        let read = v.read.and(&of.read).reading(&of.size());
        Box::new(Checked::of([&read]))
    }

    fn list(&mut self, _: &Grown, items: Vec<Box<Walked>>) -> Box<Walked> {
        let unboxed: Vec<Walked> = items.into_iter().map(|item| *item).collect();
        let shape = Shape {
            size: Some(Walks::default()),
            each: unboxed.first().map(|item| Box::new(item.shape.clone())),
            items: Some(unboxed.clone()),
            ..Shape::default()
        };
        Box::new(Walked::shaped(shape, &unboxed))
    }

    fn set(&mut self, _: &Grown, items: Vec<Box<Walked>>) -> Box<Walked> {
        self.list(&Grown::Fixed, items)
    }

    fn empty_map(&mut self, _: &Grown) -> Box<Walked> {
        Box::new(Walked::shaped(
            Shape {
                size: Some(Walks::default()),
                ..Shape::default()
            },
            [],
        ))
    }

    fn map(&mut self, _: &Grown, pairs: Vec<(Box<Walked>, Box<Walked>)>) -> Box<Walked> {
        let parts: Vec<&Walked> = pairs
            .iter()
            .flat_map(|(k, v)| [k.as_ref(), v.as_ref()])
            .collect();
        Box::new(Walked::shaped(
            Shape {
                size: Some(Walks::default()),
                ..Shape::default()
            },
            parts,
        ))
    }

    fn range(&mut self, low: Box<Walked>, high: Box<Walked>, _: &Grown) -> Box<Walked> {
        let size = if low.shape.number.is_some() && high.shape.number.is_some() {
            Walks::default()
        } else {
            let low_w = low.rows().unwrap_or_default();
            let high_w = high.rows().unwrap_or_default();
            low_w.or(&high_w)
        };
        Box::new(Walked::shaped(
            Shape {
                size: Some(size),
                ..Shape::default()
            },
            [low.as_ref(), high.as_ref()],
        ))
    }

    fn make(&mut self, _: &Grown, at: ArmAt<'m>, parts: Vec<Box<Walked>>) -> Box<Walked> {
        if at.is_tuple() {
            let size = parts
                .iter()
                .fold(Walks::default(), |acc, p| acc.or(&p.size()));
            let mut made = Walked::of(parts.iter().map(Box::as_ref));
            made.shape.size = Some(size);
            return Box::new(made);
        }
        match <[Box<Walked>; 1]>::try_from(parts) {
            Ok([mut whole]) if at.is_held() => {
                whole.shape.held = Some(true);
                whole
            }
            Ok([mut whole]) => {
                whole.shape.held = None;
                whole
            }
            Err(parts) => {
                let mut made = Walked::of(parts.iter().map(Box::as_ref));
                made.shape.held = at.is_absent().then_some(false);
                Box::new(made)
            }
        }
    }

    fn part(&mut self, v: Box<Walked>, part: PartAt<'m>, _: &Grown, _: &Grown) -> Box<Walked> {
        let Some(field) = part.field() else {
            return v;
        };
        let shape = Shape {
            size: Some(Walks::one(Col::Decl(field.symbol()))),
            exact: true,
            ..Shape::default()
        };
        Box::new(Walked::shaped(shape, [v.as_ref()]))
    }

    fn is_arm(&mut self, v: Box<Walked>, arm: ArmAt<'m>, _: &Grown) -> Box<Checked> {
        if let Some(held) = v.shape.held {
            let base = *self.truth_of(arm.is_held() == held);
            return Box::new(Checked {
                read: v.read,
                ..base
            });
        }
        Box::new(Checked::of([&v.read]))
    }

    fn inject(&mut self, v: Box<Walked>, _: &Grown, _: &Grown) -> Box<Walked> {
        v
    }

    fn provide(&mut self, v: Box<Walked>, _: &Grown, _: &Grown, _: ProvidedAt) -> Box<Walked> {
        v
    }

    fn whole_part(&mut self, v: Box<Walked>, _: &Grown, _: &Grown) -> Box<Walked> {
        v
    }

    /// Each arm of a `match` is its own walk, unconditionally unioned with no guard filtering.
    fn choose(
        &mut self,
        _: &Grown,
        cases: Vec<(Box<Checked>, Box<Walked>)>,
        _: bool,
    ) -> Box<Walked> {
        let mut read = Read::default();
        let mut size: Option<Walks> = None;
        let mut count: Option<Walks> = None;
        let mut each: Option<Box<Shape>> = None;
        let mut number: Option<Rational> = None;
        let mut same_number = true;
        for (idx, (test, value)) in cases.into_iter().enumerate() {
            read = read.and(&test.read).and(&value.read);
            if let Some(ref s) = value.shape.size {
                size = Some(size.map_or_else(|| s.clone(), |acc| acc.or(s)));
            }
            if let Some(c) = value.rows() {
                count = Some(count.map_or(c.clone(), |acc| acc.or(&c)));
            }
            if each.is_none() {
                each = value.shape.each;
            }
            if idx == 0 {
                number = value.shape.number;
            } else if value.shape.number != number {
                same_number = false;
            }
        }
        let shape = Shape {
            size,
            count: if same_number && number.is_some() {
                None
            } else {
                count
            },
            number: if same_number { number } else { None },
            each,
            ..Shape::default()
        };
        Box::new(Walked { read, shape })
    }

    fn failed(&mut self, _: Unmeant<'m>, _: &Grown) -> Box<Walked> {
        let mut failed = Walked::default();
        failed.read.unmeant = true;
        Box::new(failed)
    }

    fn tracks_value_cost(&self) -> bool {
        true
    }

    fn bound_value(&mut self, mut value: Box<Walked>) -> Box<Walked> {
        value.clear_read();
        value
    }

    fn bound_truth(&mut self, mut truth: Box<Checked>) -> Box<Checked> {
        truth.clear_read();
        truth
    }

    fn after(&mut self, evaluated: &[Box<Walked>], mut result: Box<Walked>) -> Box<Walked> {
        result.read = Walked::of(evaluated.iter().map(Box::as_ref))
            .read
            .and(&result.read);
        result
    }

    fn after_truth(&mut self, evaluated: &[Box<Walked>], mut result: Box<Checked>) -> Box<Checked> {
        result.read = Walked::of(evaluated.iter().map(Box::as_ref))
            .read
            .and(&result.read);
        result
    }
}

macro_rules! walk_natives {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
        impl<'m> CoreNatives<'m> for WalkDomain {
            $( fn $method(
                &mut self,
                $first: Box<Walked>,
                $($rest: Box<Walked>,)*
                _: &Grown,
            ) -> Option<Box<Walked>> {
                Some(Box::new(native(fair_terms::Op::$variant, &$first, &[$(&$rest),*])))
            } )*
        }
    };
}

fair_terms::with_computations!(walk_natives);

fn native(op: fair_terms::Op, first: &Walked, rest: &[&Walked]) -> Walked {
    use fair_terms::Op;
    let each = first.shape.each.as_deref().cloned().unwrap_or_default();
    let (reads, shape) = match op {
        Op::Length => (
            true,
            Shape {
                count: Some(first.size()),
                exact: first.shape.exact,
                ..Shape::default()
            },
        ),
        Op::UnionAll | Op::Flatten => {
            let nested = first.size().nest(&each.size.unwrap_or_default());
            (
                false,
                Shape {
                    size: Some(nested.clone()),
                    each: each.each,
                    ..Shape::default()
                },
            )
        }
        Op::SetOf | Op::Dedupe => (true, first.shape.clone()),
        Op::Index | Op::Median => (true, Shape::default()),
        Op::Take | Op::Drop => (false, first.shape.within()),
        Op::InsertAt | Op::ReplaceAt | Op::Keys | Op::Values | Op::Entries | Op::Zip => {
            (false, first.shape.unwritten())
        }
        Op::OrderedUnion => {
            let size = rest
                .iter()
                .fold(first.size(), |acc, one| acc.or(&one.size()));
            (
                false,
                Shape {
                    size: Some(size),
                    ..first.shape.unwritten()
                },
            )
        }
        Op::First | Op::Nth | Op::Lookup => (false, each.one_of()),
        Op::Sees
        | Op::SplitOnce
        | Op::Split
        | Op::StartsWith
        | Op::Under
        | Op::PathText
        | Op::Lines
        | Op::SplitLines
        | Op::Trim
        | Op::Paragraphs
        | Op::Absolute
        | Op::Plain
        | Op::Parent
        | Op::Extension
        | Op::BaseName
        | Op::Stem
        | Op::JoinPath
        | Op::Abs
        | Op::Fresh
        | Op::Head
        | Op::Tail
        | Op::EndsWith
        | Op::Contains
        | Op::TrimEnd
        | Op::Lower
        | Op::Words
        | Op::Chars
        | Op::Decimal
        | Op::ParseDecimal => (false, Shape::default()),
    };
    let mut read = if reads {
        first.read.reading(&first.size())
    } else if matches!(op, Op::UnionAll | Op::Flatten) {
        first
            .read
            .reading(shape.size.as_ref().unwrap_or(&Walks::default()))
    } else {
        first.read.clone()
    };
    for one in rest {
        read = read.and(&one.read);
    }
    Walked { read, shape }
}

impl<'m> World<'m> for WalkDomain {
    type Ranges = Box<Over>;
    type Callee = ();
    type Func = ();

    fn fresh(&mut self, _: &Grown, of: Entity<'m>) -> Box<Walked> {
        let size = of
            .origin()
            .or(self.current)
            .map(|sym| Walks::one(Col::Decl(sym)));
        let shape = Shape {
            size,
            exact: true,
            ..Shape::default()
        };
        Box::new(Walked::shaped(shape, []))
    }

    fn under<T>(&mut self, _: Box<Checked>, read: impl FnOnce(&mut Self) -> T) -> T {
        read(self)
    }

    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        read(self)
    }

    fn assume(&mut self, holds: Box<Checked>, given: Given<'m>) {
        let capped = holds.capped.into_iter().filter(|col| match col {
            Col::Decl(of) => given.types_each(*of),
            Col::Call(..) => given.is_refinement(),
        });
        self.capped.extend(capped);
    }

    fn read_open(&mut self, _: ReadOpen<'m>, _: Option<Box<Checked>>) {}

    fn callee(&mut self, _: Calling<'m>) {}

    fn computed_callee(&mut self, _: Calling<'m>) {}

    fn function(&mut self, (): &(), _: &[Grown], _: &Grown) {}

    fn apply(&mut self, (): &(), at: CallAt<'m>, args: &[Box<Walked>]) -> Box<Walked> {
        let given = Walked::of(args.iter().map(Box::as_ref));
        let Some(of) = at.read_by() else {
            return Box::new(given);
        };
        let of = of.callee().symbol();
        self.calls = self.calls.wrapping_add(1);
        let shape = Shape {
            size: Some(Walks::one(Col::Call(of, self.calls))),
            exact: true,
            ..Shape::default()
        };
        let unboxed: Vec<Walked> = args.iter().map(|a| (**a).clone()).collect();
        let read = if let Some(stated) = self.stated_at(of, &unboxed) {
            given.read.and(&stated)
        } else if let Some(cols) = self.std_cols.get(&of) {
            cols.iter()
                .filter_map(|idx| args.get(*idx))
                .fold(given.read, |acc, arg| acc.reading(&arg.size()))
        } else {
            let mut r = given.read;
            r.unknown.insert(of);
            r
        };
        Box::new(Walked { read, shape })
    }

    fn call(
        &mut self,
        (): &(),
        at: CallAt<'m>,
        args: Vec<Box<Walked>>,
        _: &Grown,
        body: CallBody<'_, Self, Box<Walked>>,
        _: ValueHolds<'_, Self, Box<Checked>, Box<Walked>>,
    ) -> Box<Walked> {
        let given = Walked::of(args.iter().map(Box::as_ref)).read;
        let of = at.read_by().map(|of| of.callee().symbol());
        if let Some(of) = of
            && self.open.contains(&of)
        {
            let unboxed: Vec<Walked> = args.into_iter().map(|a| *a).collect();
            let read = if let Some(stated) = self.stated_at(of, &unboxed) {
                given.and(&stated)
            } else if let Some(cols) = self.std_cols.get(&of) {
                cols.iter()
                    .filter_map(|idx| unboxed.get(*idx))
                    .fold(given, |acc, arg| acc.reading(&arg.size()))
            } else {
                let mut r = given;
                r.unknown.insert(of);
                r
            };
            return Box::new(Walked {
                read,
                shape: Shape::default(),
            });
        }
        self.open.extend(of);
        let gave = *body(self);
        if of.is_some() {
            self.open.pop();
        }
        let read = match of {
            Some(of) if self.stated.contains_key(&of) => {
                let unboxed: Vec<Walked> = args.into_iter().map(|a| *a).collect();
                let stated = self.stated_at(of, &unboxed).unwrap_or_default();
                given.and(&stated)
            }
            _ => given.and(&gave.read),
        };
        Box::new(Walked { read, ..gave })
    }

    fn made(&mut self, _: CallAt<'m>, args: Vec<(Box<Walked>, Grown)>) -> Box<Checked> {
        Box::new(Checked::of(args.iter().map(|(arg, _)| &arg.read)))
    }

    fn gave(&mut self, _: CallAt<'m>, args: Vec<(Box<Walked>, Grown)>, _: &Grown) -> Box<Walked> {
        Box::new(Walked::of(args.iter().map(|(arg, _)| arg.as_ref())))
    }

    fn over_items(&mut self, items: Vec<Box<Walked>>, _: &Grown) -> Box<Over> {
        let listed = self.list(&Grown::Fixed, items);
        self.over_collection(listed, &Grown::Fixed)
    }

    fn over_collection(&mut self, of: Box<Walked>, _: &Grown) -> Box<Over> {
        Box::new(Over {
            size: of.size(),
            read: of.read,
            each: of.shape.each,
            items: of.shape.items,
        })
    }

    fn over_sort(
        &mut self,
        sort: &Grown,
        _: Unmeant<'m>,
        _: ValueHolds<'_, Self, Box<Checked>, Box<Walked>>,
    ) -> Box<Over> {
        let grown = match *sort {
            Grown::Collections => self.unbounded,
            Grown::Fixed | Grown::With(_) => *sort,
        };
        let size = match grown {
            Grown::With(sym) => Walks::one(Col::Decl(sym)),
            Grown::Fixed | Grown::Collections => Walks::default(),
        };
        Box::new(Over {
            read: Read::default(),
            size,
            each: None,
            items: None,
        })
    }

    fn over_range(
        &mut self,
        (low, high): (Box<Walked>, Box<Walked>),
        _: Option<usize>,
        _: &Grown,
    ) -> Box<Over> {
        let range = self.range(low, high, &Grown::Fixed);
        self.over_collection(range, &Grown::Fixed)
    }

    fn every(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Walked>>,
    ) -> Box<Checked> {
        let size = WalkDomain::repeat_size(&over.size, vars);
        let mut read = Read::default();
        for member in Self::members(&over, vars) {
            let member = Box::new(member);
            let holds = body(self, &vec![member; vars]);
            read = read.and(&looped(&over, &size, &holds.read));
        }
        Box::new(Checked::of([&read]))
    }

    fn some(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Walked>>,
    ) -> Box<Checked> {
        self.every(over, vars, body)
    }

    fn count(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Walked>>,
        _: &Grown,
    ) -> Box<Walked> {
        let size = WalkDomain::repeat_size(&over.size, vars);
        let mut read = Read::default();
        for member in Self::members(&over, vars) {
            let member = Box::new(member);
            let holds = body(self, &vec![member; vars]);
            read = read.and(&looped(&over, &size, &holds.read));
        }
        Box::new(Walked {
            read,
            shape: Shape {
                count: Some(size),
                ..Shape::default()
            },
        })
    }

    fn sum(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Walked>>,
        _: &Grown,
    ) -> Box<Walked> {
        let mut reads = Vec::new();
        for member in Self::members(&over, 1) {
            let member = Box::new(member);
            let (filter, value) = body(self, &member);
            let inner = filter
                .as_deref()
                .map_or_else(|| value.read.clone(), |f| f.read.and(&value.read));
            let read = looped(&over, &over.size, &inner);
            reads.push(Walked {
                read,
                shape: Shape {
                    count: value.shape.count.as_ref().map(|c| over.size.nest(c)),
                    ..Shape::default()
                },
            });
        }
        self.either(&over, reads, Shape::default())
    }

    fn image(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Walked>>,
        _: &Grown,
    ) -> Box<Walked> {
        let mut reads = Vec::new();
        for member in Self::members(&over, 1) {
            let member = Box::new(member);
            let (filter, value) = body(self, &member);
            let inner = filter
                .as_deref()
                .map_or_else(|| value.read.clone(), |f| f.read.and(&value.read));
            let read = looped(&over, &over.size, &inner);
            reads.push(Walked {
                read,
                shape: Shape {
                    size: Some(over.size.clone()),
                    each: Some(Box::new(value.shape)),
                    ..Shape::default()
                },
            });
        }
        let empty = Shape {
            size: Some(Walks::default()),
            ..Shape::default()
        };
        self.either(&over, reads, empty)
    }

    fn extreme(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Walked>>,
        _: bool,
        _: &Grown,
    ) -> Box<Walked> {
        let mut reads = Vec::new();
        for member in Self::members(&over, 1) {
            let member = Box::new(member);
            let (filter, value) = body(self, &member);
            let inner = filter
                .as_deref()
                .map_or_else(|| value.read.clone(), |f| f.read.and(&value.read));
            let read = looped(&over, &over.size, &inner);
            reads.push(Walked {
                read,
                shape: value.shape,
            });
        }
        self.either(&over, reads, Shape::default())
    }

    fn first_by(
        &mut self,
        over: Box<Over>,
        keys: MemberKeys<'_, Self, Box<Checked>, Box<Walked>>,
        _: bool,
        _: &Grown,
    ) -> Box<Walked> {
        let mut reads = Vec::new();
        for member in Self::members(&over, 1) {
            let member = Box::new(member);
            let (filter, keys) = keys(self, &member);
            let keys_read = keys
                .iter()
                .fold(Read::default(), |sum, (key, _)| sum.and(&key.read));
            let inner = filter
                .as_deref()
                .map_or(keys_read.clone(), |f| f.read.and(&keys_read));
            let read = looped(&over, &over.size, &inner);
            reads.push(Walked {
                read,
                shape: member.shape,
            });
        }
        self.either(&over, reads, Shape::default())
    }

    fn law(
        &mut self,
        _: &[Grown],
        _: &[Grown],
        _: LawBody<'_, Self, Box<Checked>, Box<Walked>>,
        _: bool,
        _: Given<'m>,
    ) -> bool {
        false
    }
}

/// Computes `std.model.walks_of(target)` for a function, op, or provided definition.
pub(crate) fn walks_of(
    within: &Interpreted,
    target: Holder,
    of: FnId,
) -> Result<BTreeSet<Vec<Sym>>, NoValue> {
    let sym = Sym::of_holder(target).ok_or(NoValue::Model(of.symbol()))?;
    within.walks_cached(sym, || {
        let mut reader = WalkReader::over(within);
        reader.walks(sym, of)
    })
}

struct WalkReader<'m> {
    session: Interpreting<'m, WalkDomain>,
    domain: WalkDomain,
}

impl<'m> WalkReader<'m> {
    fn over(within: &'m Interpreted) -> WalkReader<'m> {
        let session = Interpreting::evaluating(within);
        let model = session.model;
        let signed = model.signed();
        let collects = |param: &ParamId| {
            let ty = signed.sigs().of(*param);
            ty.is_ok_and(|ty| signed.types().ty(*ty).unrefined().element().is_some())
        };
        let std_cols = model
            .every::<kind::Fn>()
            .filter(|f| !signed.names().symbols().is_design(f.id()))
            .map(|function| {
                let params = signed.sigs().of(function.id()).map(|sig| &sig.params[..]);
                let cols = params
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| collects(p))
                    .map(|(at, _)| at)
                    .collect();
                (function.id().symbol(), cols)
            })
            .collect();
        let int_sym = signed
            .types()
            .int_ty()
            .and_then(|ty| signed.types().ty(ty).laid_out_by())
            .map(fair_names::symbols::Group::symbol);
        let mut reader = WalkReader {
            session,
            domain: WalkDomain {
                stated: BTreeMap::new(),
                std_cols,
                calls: 0,
                standing_capped: BTreeSet::new(),
                capped: BTreeSet::new(),
                open: Vec::new(),
                current: None,
                unbounded: int_sym.map_or(Grown::Fixed, Grown::With),
            },
        };
        reader.read_through();
        reader
    }

    /// Queries every library function carrying `via reads_through` for every design
    /// function, inherent op, interface op, and provided definition.
    fn read_through(&mut self) {
        let model = self.session.model;
        let mark = model.handle::<kind::Record>(model.vocab().reads_through());
        let providers: Vec<FnId> = model
            .every::<kind::Fn>()
            .filter(|f| f.carries(mark))
            .map(|f| f.id())
            .collect();
        if providers.is_empty() {
            return;
        }
        let targets: Vec<Sym> = model
            .signed()
            .names()
            .symbols()
            .design_ids()
            .filter(|&sym| {
                FnId::of(sym).is_some()
                    || MethodId::of(sym).is_some()
                    || OpId::of(sym).is_some()
                    || AnswerId::of(sym).is_some()
            })
            .collect();
        for sym in targets {
            for &provider in &providers {
                self.domain.capped.clone_from(&self.domain.standing_capped);
                self.domain.current = Some(sym);
                let result =
                    self.session
                        .call_reads_through(provider, Holder::Decl(sym), &mut self.domain);
                let capped = std::mem::take(&mut self.domain.capped);
                self.keep_const_caps(&capped);
                let Ok(Some(val)) = result else {
                    continue;
                };
                if val.shape.held == Some(true) && val.read.unknown.is_empty() && !val.read.unmeant
                {
                    let walks = val.read.walks.or(&val.size());
                    let filtered = Walks(
                        walks
                            .0
                            .into_iter()
                            .filter_map(|w| {
                                let kept: Vec<Col> =
                                    w.into_iter().filter(|c| !capped.contains(c)).collect();
                                (!kept.is_empty()).then_some(kept)
                            })
                            .collect(),
                    );
                    let params = self.params_of(sym);
                    self.domain.stated.insert(
                        sym,
                        Stated {
                            params,
                            walks: filtered,
                        },
                    );
                    break;
                }
            }
        }
        self.domain.current = None;
    }

    fn params_of(&self, sym: Sym) -> Vec<Option<Sym>> {
        let model = self.session.model;
        let sigs = model.signed().sigs();
        if let Some(id) = FnId::of(sym) {
            return sigs
                .of(id)
                .map_or(&[][..], |sig| &sig.params[..])
                .iter()
                .map(|p| Some(p.symbol()))
                .collect();
        }
        if let Some(id) = MethodId::of(sym) {
            return sigs
                .of(id)
                .map_or(&[][..], |sig| &sig.params[..])
                .iter()
                .map(|p| Some(p.symbol()))
                .collect();
        }
        if let Some(op) = OpId::of(sym) {
            let mut params = vec![None];
            if let Ok(sig) = sigs.of(op) {
                params.extend(sig.inputs.iter().map(|_| None));
            }
            return params;
        }
        Vec::new()
    }

    fn keep_const_caps(&mut self, capped: &BTreeSet<Col>) {
        for &col in capped {
            if let Col::Decl(sym) = col
                && ConstId::of(sym).is_some()
            {
                self.domain.standing_capped.insert(col);
            }
        }
    }

    fn walks(&mut self, sym: Sym, of: FnId) -> Result<BTreeSet<Vec<Sym>>, NoValue> {
        let model = self.session.model;
        if let Some(stated) = self.domain.stated.get(&sym) {
            return Ok(stated.walks.finish(&self.domain.standing_capped));
        }
        let callable = if let Some(id) = FnId::of(sym) {
            Callable::Fn(id)
        } else if let Some(id) = MethodId::of(sym) {
            Callable::Method(id)
        } else if let Some(id) = AnswerId::of(sym) {
            Callable::Answer(id)
        } else if OpId::of(sym).is_some() {
            return Err(NoValue::Model(sym));
        } else {
            return Err(NoValue::Model(of.symbol()));
        };
        if !crate::interp::laws::gives_value(model.bodies(), callable) {
            return Err(NoValue::Model(sym));
        }
        let opened = model
            .bodies()
            .open(callable)
            .map_err(|why| NoValue::Error(why.clone()))?;
        let Some(body) = opened else {
            return Err(NoValue::Model(sym));
        };
        self.domain.capped.clone_from(&self.domain.standing_capped);
        self.domain.current = Some(sym);
        self.domain.open.push(sym);
        let value = self.session.reading(body.root(), &mut self.domain);
        self.domain.open.pop();
        self.domain.current = None;
        let capped = std::mem::take(&mut self.domain.capped);
        self.keep_const_caps(&capped);
        let value = value?.map_or_default(|boxed| *boxed);
        if let Some(&unknown) = value.read.unknown.iter().next() {
            return Err(NoValue::Model(unknown));
        }
        if value.read.unmeant {
            return Err(NoValue::Model(sym));
        }
        Ok(value.read.walks.finish(&capped))
    }
}
