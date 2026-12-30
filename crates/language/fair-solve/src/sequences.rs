//! Sequences: lists, and texts as sequences of chars. An operation on
//! sequences is an application under equality, so equal arguments give
//! equal results, and the store folds the operations on sequences written.
//!
//! As a sequence enters the tree the theory states its length, at least 0
//! and what its operation gives, that a member of its members stands at a
//! place, where `index` puts its element, and from which place a sequence
//! it contains stands in it. A model gives each class of sequences the
//! elements written, where it holds one, or else the length arithmetic
//! gave it and the element at each place an `at` of the class reads. Where
//! an operation evaluates to other elements than its class has, the theory
//! states the operation's element at that place, and that two sequences
//! that are one agree there. A member an operation's members lack, a place
//! before `index`'s that holds the element, a place a sequence held not to
//! contain another holds it from, and two classes with one value are each
//! ruled out the same way.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use crate::answer::{Checked, Defect, Limit, Unanswered, Unknown};
use crate::axiom::{Axiom, Contained, FlatJoin, Holder, Indexed, SeqMoved, Trimmed};
use crate::extensional::{Alike, Extensional};
use crate::model::{Eval, Reader, Valuation};
use crate::store::head::{DecimalOp, Moving, SeqOp, Symbol};
use crate::store::node::EqualityLeaf;
use crate::store::sort::held::FnSym;
use crate::store::sort::{SortForm, TermId};
use crate::store::term::{SeqCount, Store};
use crate::store::value::Value;
use crate::theory::{Enters, Reads, Refines};

/// Maximum concrete sequence length unrolled in one `SeqCountUnroll` axiom.
const MOST_COUNT_UNROLL: usize = 128;

/// The most elements of a sequence a model writes out: a longer one takes the
/// memory of the machine.
const MOST_WRITTEN: i128 = 1 << 17;

/// The sequences in the tree, and the facts stated of them.
#[derive(Default)]
pub(crate) struct Sequences {
    /// Each sequence term in the tree.
    seqs: Vec<TermId>,
    /// Each element at a place in the tree.
    ats: Vec<TermId>,
    /// The elements at a place of each sequence.
    ats_of: HashMap<TermId, Vec<TermId>>,
    /// Each set of a sequence's members in the tree.
    members: Vec<TermId>,
    /// Each membership `x ∈ members(seq)` in the tree where `x` is an `at` on `seq`: `(member, x, seq)`.
    member_checks: Vec<(TermId, TermId, TermId)>,
    /// Every element term `x` appearing in any `x ∈ members(seq)` in the tree.
    member_terms: Vec<TermId>,
    /// Each `index` in the tree.
    indexes: Vec<Indexed>,
    /// Each `last_index` in the tree.
    last_indexes: Vec<Indexed>,
    /// Each `trim_end` in the tree.
    trimmed: Vec<Trimmed>,
    /// Each `contains` in the tree.
    contains: Vec<Contained>,
    /// Each `flatten(lists)` in the tree: `(flat, lists)`.
    flattens: Vec<(TermId, TermId)>,
    /// Each registered `count_fn(seq)` in the tree: `(app, spec, seq)`.
    counts: Vec<(TermId, SeqCount, TermId)>,
    /// `(func, seq, n)` pairs whose `take`/`drop` count split axiom was already stated.
    count_splits: HashSet<(FnSym, TermId, TermId)>,
    /// Each sequence equality leaf in the tree, prioritized for extensionality
    /// before general value-colliding sequence pairs.
    eqs: Vec<(TermId, TermId)>,
    /// The facts of the terms that entered, not yet stated.
    unstated: Vec<Axiom>,
    /// The facts stated against a model.
    done: HashSet<Differs>,
    tied: Extensional,
}

/// Where a model's evaluation differs from what a class of sequences holds.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Differs {
    /// The operation's element at the place.
    Element { op: SeqMoved, place: Holder },
    /// Two sequences of one class agree in length, or at the place.
    Agree {
        a: TermId,
        b: TermId,
        place: Option<Holder>,
    },
    /// A symbolic index into a written sequence equals the element at `at`.
    WrittenAt {
        seq: TermId,
        index: TermId,
        at: usize,
    },
    /// A read of a sequence one with the written `seq`, at a symbolic
    /// index, is the element at `at`.
    ReadAt {
        seq: TermId,
        read: TermId,
        at: usize,
    },
    /// The element at the place is a member.
    Member { seq: TermId, place: Holder },
    /// A membership held true whose value does not appear in the sequence.
    NotElement(TermId, TermId, TermId),
    /// The place before `index`'s holds the element.
    First { index: Indexed, place: Holder },
    /// The place after `last_index`'s holds the element.
    Last { index: Indexed, place: Holder },
    /// The place in `seq` holds an element other than `x`, forcing `trim_end` past it.
    TrimEndAt { trimmed: Trimmed, place: Holder },
    /// The sequence held not to contain another holds it from the place.
    ContainsAt { contains: Contained, place: Holder },
    /// The sequence held not to contain another equals `join`, which has the
    /// other's parts in a row.
    ContainsJoined { contains: Contained, join: TermId },
    /// The sequence held not to contain another contains, as `outer` says, one that does.
    ContainsThrough {
        contains: Contained,
        outer: Contained,
        inner: Contained,
    },
    /// The decimal text holds at the place what stands there in no text of an
    /// int.
    Figure { text: TermId, place: Holder },
    /// Flattening a sequence equal to a join disagrees with flattening its operands.
    FlattenJoin(FlatJoin),
    /// Flattening a sequence of concrete length `count` disagrees with its elements.
    FlattenUnroll {
        flat: TermId,
        lists: TermId,
        count: usize,
    },
    /// An element of `lists[index]` is missing from `members(flatten(lists))`.
    FlattenMemberIn {
        flat: TermId,
        lists: TermId,
        index: Holder,
        x: TermId,
    },
    /// Members of a joined sequence equal the union of its operands' members.
    JoinMembers {
        seq: TermId,
        join: TermId,
        a: TermId,
        b: TermId,
    },
    /// Count of a sequence equal to a literal list.
    CountListed {
        spec: SeqCount,
        seq: TermId,
        listed: TermId,
    },
    /// Algebraic count law for a sequence equal to a moving sequence op.
    CountMoved {
        spec: SeqCount,
        seq: TermId,
        op: SeqMoved,
    },
    /// Witness index for a non-zero or non-full sequence count.
    CountWitness {
        app: TermId,
        seq: TermId,
        spec: SeqCount,
        positive: bool,
    },
    /// Valid index bounding a sequence count away from 0 or `length(seq)`.
    CountAt {
        app: TermId,
        seq: TermId,
        place: Holder,
        spec: SeqCount,
        positive: bool,
    },
    /// Exact indicator-sum unrolling of a sequence count at concrete length `count`.
    CountUnroll {
        app: TermId,
        seq: TermId,
        spec: SeqCount,
        count: usize,
    },
    /// A joined sequence, with what each of its parts is known to be.
    JoinedAs {
        seq: TermId,
        known: Box<[(TermId, TermId)]>,
    },
    /// A sequence cut at a place written, one with the written or joined
    /// `join`.
    CutJoined { cut: TermId, join: TermId },
    /// Two classes have one value.
    Extensional(Alike),
}

impl Enters for Sequences {
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        if let Some(EqualityLeaf::Same(a, b)) = store.get(t).node.equality_leaf()
            && matches!(store.sort(a).0, SortForm::Seq(_))
        {
            self.eqs.push((a, b));
        }
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        if matches!(store.sort(t).0, SortForm::Seq(_)) {
            self.seqs.push(t);
            self.unstated.push(Axiom::SeqLength(t));
        }
        let Some(app) = store.app(t) else {
            return;
        };
        let (head, args) = (app.head(), app.args());
        let seq = match head {
            Symbol::Seq(seq) => seq,
            Symbol::Member => {
                self.member_applied(store, t, args);
                return;
            }
            Symbol::Fn(f) => {
                self.count_applied(store, t, f, args);
                return;
            }
            Symbol::Size
            | Symbol::Set(_)
            | Symbol::Map(_)
            | Symbol::Make(_)
            | Symbol::Decimal(_) => return,
        };
        match seq.op {
            SeqOp::At => {
                self.ats.push(t);
                self.ats_of.entry(args[0]).or_default().push(t);
            }
            // A set of a sequence's members.
            SeqOp::Members(_) => {
                self.members.push(t);
                if let Some((SeqOp::Moves(Moving::Join), join_args)) = store.seq_app(args[0])
                    && let &[a, b] = join_args
                {
                    self.unstated.push(Axiom::SeqJoinMembers {
                        seq: args[0],
                        join: args[0],
                        a,
                        b,
                    });
                }
            }
            SeqOp::Flatten(_) => {
                self.flattens.push((t, args[0]));
                self.unstated.push(Axiom::SeqFlatten {
                    flat: t,
                    lists: args[0],
                });
            }
            SeqOp::Index => {
                let index = Indexed {
                    index: t,
                    seq: args[0],
                    x: args[1],
                };
                self.indexes.push(index);
                self.unstated.push(Axiom::SeqIndex(index));
            }
            SeqOp::LastIndex => {
                let index = Indexed {
                    index: t,
                    seq: args[0],
                    x: args[1],
                };
                self.last_indexes.push(index);
                self.unstated.push(Axiom::SeqLastIndex(index));
            }
            SeqOp::TrimEnd => {
                let trimmed = Trimmed {
                    out: t,
                    seq: args[0],
                    x: args[1],
                };
                self.trimmed.push(trimmed);
                self.unstated.push(Axiom::SeqTrimEnd(trimmed));
            }
            SeqOp::Contains => {
                let contains = Contained {
                    contains: t,
                    whole: args[0],
                    part: args[1],
                };
                self.contains.push(contains);
                self.unstated.push(Axiom::SeqContains(contains));
            }
            // At a place written, as a `match` takes a list apart. At a place
            // computed the two cases cost a search more than they settle.
            SeqOp::Moves(Moving::Take | Moving::Drop) if store.int_of(args[1]).is_some() => {
                let cuts = store.choices(args[0]).into_iter().filter(|&of| {
                    matches!(store.seq_app(of), Some((SeqOp::Moves(Moving::Join), _)))
                });
                let cuts = cuts.map(|join| Axiom::SeqCutJoined { cut: t, join });
                self.unstated.extend(cuts);
            }
            // The operations the theory notes nothing more of.
            SeqOp::Listed | SeqOp::Moves(_) | SeqOp::Length => {}
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        Ok(std::mem::take(&mut self.unstated))
    }
}

impl Sequences {
    /// The facts of a membership of a term in a sequence's members.
    fn member_applied<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        t: TermId,
        args: &[TermId],
    ) {
        if let &[x, set] = args
            && let Some((SeqOp::Members(_), of)) = store.seq_app(set)
            && let Some(&seq) = of.first()
        {
            self.member_terms.push(x);
            if store
                .seq_app(x)
                .is_some_and(|(op, at_args)| op == SeqOp::At && at_args[0] == seq)
            {
                self.member_checks.push((t, x, seq));
            } else {
                self.unstated.push(Axiom::SeqMember { member: t, x, seq });
                if let Some((SeqOp::Flatten(_), flat_args)) = store.seq_app(seq)
                    && let Some(&lists) = flat_args.first()
                {
                    self.unstated.push(Axiom::SeqFlattenMember {
                        member: t,
                        x,
                        lists,
                    });
                }
            }
        }
    }

    /// The eager bounds and algebraic facts of a registered sequence count `f(seq)`.
    fn count_applied<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        t: TermId,
        f: FnSym,
        args: &[TermId],
    ) {
        let (Some(spec), &[seq]) = (store.seq_count_of(f), args) else {
            return;
        };
        self.counts.push((t, spec, seq));
        self.unstated.push(Axiom::SeqCountBounds { app: t, seq });
        if let Some(items) = store.written(seq)
            && items.len() <= MOST_COUNT_UNROLL
        {
            self.unstated.push(Axiom::SeqCountListed {
                spec,
                seq,
                listed: seq,
            });
        } else if let Some((op, op_args)) = store.seq_app(seq)
            && let Some(how) = op.moving()
        {
            let emit = match how {
                Moving::Take | Moving::Drop => self
                    .count_splits
                    .insert((spec.func, op_args[0], op_args[1])),
                Moving::Join | Moving::Insert | Moving::Replace => true,
                Moving::Singly(_) => false,
            };
            if emit {
                self.unstated.push(Axiom::SeqCountMoved {
                    spec,
                    seq,
                    op: SeqMoved {
                        t: seq,
                        how,
                        args: op_args.into(),
                    },
                });
            }
        }
    }

    /// Differences where a read `SeqCount` application disagrees with the model's sequence.
    fn differs_counts<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        eval: &mut Eval<'_, K>,
        view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        for &(app, spec, seq) in &self.counts {
            if !held.reads().term(app) {
                continue;
            }
            let (Some(got), Some(said)) = (eval.value(app)?.as_int(), held.held(app)?.as_int())
            else {
                continue;
            };
            if got == said {
                continue;
            }
            if self.differs_count_algebraic(store, held, spec, seq, out) {
                continue;
            }
            self.differs_count_model(
                (store, held, eval),
                (app, spec, seq),
                (got, said),
                view_of,
                out,
            )?;
        }
        Ok(())
    }

    /// Emits unstated algebraic (`CountListed`/`CountMoved`) differences across `seq`'s
    /// equality class, returning whether at least one was queued.
    fn differs_count_algebraic<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        spec: SeqCount,
        seq: TermId,
        out: &mut Vec<Differs>,
    ) -> bool {
        let mut found = false;
        for other in held.alike(seq) {
            if other == seq {
                continue;
            }
            if let Some(items) = store.written(other)
                && items.len() <= MOST_COUNT_UNROLL
            {
                let diff = Differs::CountListed {
                    spec,
                    seq,
                    listed: other,
                };
                if !self.done.contains(&diff) {
                    out.push(diff);
                    found = true;
                }
            } else if let Some((op, op_args)) = store.seq_app(other)
                && let Some(how) = op.moving()
            {
                let diff = Differs::CountMoved {
                    spec,
                    seq,
                    op: SeqMoved {
                        t: other,
                        how,
                        args: op_args.into(),
                    },
                };
                if !self.done.contains(&diff) {
                    out.push(diff);
                    found = true;
                }
            }
        }
        found
    }

    /// Refines a disagreeing `SeqCount` application against its concrete sequence view,
    /// preferring O(1) witness or symbolic-index lemmas before exact element unrolling.
    fn differs_count_model<K: Clone + Eq + Hash>(
        &self,
        (store, held, eval): (&Store<K>, &Reader<'_, K>, &mut Eval<'_, K>),
        (app, spec, seq): (TermId, SeqCount, TermId),
        (got, said): (i128, i128),
        view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        let view = view_of(seq)?;
        let k = view.elements.len();
        let k_i128 = i128::try_from(k).unwrap_or(i128::MAX);
        if said > 0 && got == 0 {
            let diff = Differs::CountWitness {
                app,
                seq,
                spec,
                positive: true,
            };
            if !self.done.contains(&diff) {
                out.push(diff);
                return Ok(());
            }
        }
        if said < k_i128 && got == k_i128 {
            let diff = Differs::CountWitness {
                app,
                seq,
                spec,
                positive: false,
            };
            if !self.done.contains(&diff) {
                out.push(diff);
                return Ok(());
            }
        }
        if (said == 0 && got > 0) || (said == k_i128 && got < k_i128) {
            let positive = said == 0;
            for (at, elem) in view.elements.iter().enumerate() {
                if eval.holds_at(spec.var, elem.clone(), spec.pred)? == positive
                    && let Some(sym) = symbolic_place(store, held, seq, at, view_of)?
                {
                    let diff = Differs::CountAt {
                        app,
                        seq,
                        place: sym,
                        spec,
                        positive,
                    };
                    if !self.done.contains(&diff) {
                        out.push(diff);
                        return Ok(());
                    }
                }
            }
        }
        out.push(Differs::CountUnroll {
            app,
            seq,
            spec,
            count: k,
        });
        Ok(())
    }
}

/// What a class of sequences holds: the term it is read by, and its
/// elements.
struct View {
    anchor: TermId,
    elements: Vec<Value>,
    /// The term of each place an `at` of the class reads.
    places: BTreeMap<usize, TermId>,
}

/// The length arithmetic gives the sequence, where it has a length.
///
/// # Errors
/// It is longer than a sequence a model writes out.
fn length<K: Clone + Eq + Hash>(
    held: &Reader<'_, K>,
    t: TermId,
) -> Result<Option<usize>, Unanswered> {
    let length = held.store().length_of(t);
    let Some(length) = length.and_then(|length| held.number(length).as_int()) else {
        return Ok(None);
    };
    if length > MOST_WRITTEN {
        return Err(Unknown::limit(Limit::Members).into());
    }
    Ok(usize::try_from(length).ok())
}

impl Sequences {
    /// What the class of the sequence `t` holds in the model.
    fn view<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Result<View, Unanswered> {
        let store = held.store();
        let alike: Vec<TermId> = held.alike(t).collect();
        let mut places = BTreeMap::new();
        let written = (alike.iter()).find_map(|&s| Some((s, store.written(s)?.to_vec())));
        if let Some((anchor, elements)) = written {
            let ats = alike.iter().filter_map(|s| self.ats_of.get(s)).flatten();
            for &at in ats {
                let Some(args) = args_of(store, at) else {
                    continue;
                };
                let Some(place) = held.held(args[1])?.as_int() else {
                    continue;
                };
                let Ok(place) = usize::try_from(place) else {
                    continue;
                };
                if place < elements.len()
                    && (!places.contains_key(&place)
                        || (store.constant(args[1]).is_none()
                            && places
                                .get(&place)
                                .is_some_and(|&prev| store.constant(prev).is_some())))
                {
                    places.insert(place, args[1]);
                }
            }
            let elements = elements
                .iter()
                .map(|&x| held.held(x))
                .collect::<Result<_, _>>()?;
            return Ok(View {
                anchor,
                elements,
                places,
            });
        }
        let anchor = alike.first().copied().unwrap_or(t);
        let (_, element) = store.element_sort(anchor).ok_or(Defect::UNREAD)?;
        let length = length(held, anchor)?.unwrap_or(0);
        let mut elements = vec![None; length];
        let ats = alike.iter().filter_map(|s| self.ats_of.get(s)).flatten();
        for &at in ats {
            let Some(args) = args_of(store, at) else {
                continue;
            };
            let Some(place) = held.held(args[1])?.as_int() else {
                continue;
            };
            let Ok(place) = usize::try_from(place) else {
                continue;
            };
            if let Some(slot) = elements.get_mut(place) {
                if slot.is_none() {
                    *slot = Some(held.held(at)?);
                    places.insert(place, args[1]);
                } else if store.constant(args[1]).is_none()
                    && places
                        .get(&place)
                        .is_some_and(|&prev| store.constant(prev).is_some())
                {
                    places.insert(place, args[1]);
                }
            }
        }
        let elements = (elements.into_iter())
            .map(|one| one.unwrap_or_else(|| Value::default(element)))
            .collect();
        Ok(View {
            anchor,
            elements,
            places,
        })
    }
}

/// A class of sequences values a sequence.
impl Reads for Sequences {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        let SortForm::Seq(_) = held.store().sort(t).0 else {
            return None;
        };
        Some(self.view(held, t).map(|view| Value::Seq(view.elements)))
    }
}

/// The arguments of the application `t`, where it is one.
fn args_of<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> Option<&[TermId]> {
    Some(store.app(t)?.args())
}

/// The first place where `elements`, which the model gives `t`, hold what the
/// text of `t`'s int never holds there. None where `t` is no decimal text.
fn odd_figure<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    t: TermId,
    elements: &[Value],
) -> Result<Option<usize>, Unanswered> {
    let Some(app) = store.app(t) else {
        return Ok(None);
    };
    let (Symbol::Decimal(decimal), Some(&n)) = (app.head(), app.args().first()) else {
        return Ok(None);
    };
    if decimal.op != DecimalOp::Text {
        return Ok(None);
    }
    let is_below = held.held(n)?.as_int().is_some_and(|n| n < 0);
    Ok((elements.iter().enumerate()).position(|(at, element)| {
        let Value::Char(figure) = element else {
            return true;
        };
        if at == 0 && is_below {
            *figure != '-'
        } else {
            !figure.is_ascii_digit()
        }
    }))
}

/// A symbolic index for `at` in `t`, propagated from any `at` term on `t`'s
/// class or on an operand of a sequence operation in `t`'s class.
fn symbolic_place<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    t: TermId,
    at: usize,
    view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
) -> Result<Option<Holder>, Unanswered> {
    let view = view_of(t)?;
    if let Some(&term) = view.places.get(&at)
        && store.constant(term).is_none()
    {
        return Ok(Some(Holder::Term(term)));
    }
    let alike: Vec<TermId> = std::iter::once(t)
        .chain(held.alike(t).filter(|&s| s != t))
        .collect();
    for s in alike {
        let Some((op, args)) = store.seq_app(s) else {
            continue;
        };
        let Some(how) = op.moving() else {
            continue;
        };
        if let Some(found) = symbolic_place_moved(store, held, how, args, at, view_of)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Propagates a symbolic index for `at` across a moving sequence operation.
fn symbolic_place_moved<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    how: Moving,
    args: &[TermId],
    at: usize,
    view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
) -> Result<Option<Holder>, Unanswered> {
    let at_i128 = i128::try_from(at).unwrap_or(i128::MAX);
    let non_const = |view: &View, pos: usize| -> Option<TermId> {
        let &term = view.places.get(&pos)?;
        store.constant(term).is_none().then_some(term)
    };
    Ok(match how {
        Moving::Take | Moving::Singly(_) => {
            let src = view_of(args[0])?;
            non_const(&src, at).map(Holder::Term)
        }
        Moving::Replace => {
            let src = view_of(args[0])?;
            if let Some(term) = non_const(&src, at) {
                Some(Holder::Term(term))
            } else if store.constant(args[1]).is_none()
                && held.held(args[1])?.as_int() == Some(at_i128)
            {
                Some(Holder::Term(args[1]))
            } else {
                None
            }
        }
        Moving::Drop => {
            let Some(n_val) = held.held(args[1])?.as_int() else {
                return Ok(None);
            };
            let src = view_of(args[0])?;
            if n_val <= 0 {
                non_const(&src, at).map(Holder::Term)
            } else if let Ok(shift) = usize::try_from(n_val)
                && let Some(origin) = at.checked_add(shift)
                && let Some(term) = non_const(&src, origin)
            {
                Some(Holder::Shifted {
                    base: term,
                    offset: args[1],
                    sign: -1,
                })
            } else {
                None
            }
        }
        Moving::Join => {
            let left = view_of(args[0])?;
            let la = left.elements.len();
            if at < la {
                non_const(&left, at).map(Holder::Term)
            } else if store.written(args[0]).is_some() {
                // The length of a sequence written out is a number.
                let by = i128::try_from(la).unwrap_or(i128::MAX);
                non_const(&*view_of(args[1])?, at - la).map(|base| Holder::Delta { base, by })
            } else if let Some(len_a) = store.length_of(args[0]) {
                let right = view_of(args[1])?;
                let offset = at - la;
                if let Some(term) = non_const(&right, offset) {
                    Some(Holder::Shifted {
                        base: term,
                        offset: len_a,
                        sign: 1,
                    })
                } else if store.constant(len_a).is_none() {
                    Some(if offset == 0 {
                        Holder::Term(len_a)
                    } else {
                        Holder::Delta {
                            base: len_a,
                            by: i128::try_from(offset).unwrap_or(i128::MAX),
                        }
                    })
                } else {
                    None
                }
            } else {
                None
            }
        }
        Moving::Insert => {
            let Some(i_val) = held.held(args[1])?.as_int() else {
                return Ok(None);
            };
            let src = view_of(args[0])?;
            let la_i128 = i128::try_from(src.elements.len()).unwrap_or(i128::MAX);
            let put = usize::try_from(i_val.clamp(0, la_i128)).unwrap_or(0);
            match at.cmp(&put) {
                std::cmp::Ordering::Less => non_const(&src, at).map(Holder::Term),
                std::cmp::Ordering::Equal => ((0..=la_i128).contains(&i_val)
                    && store.constant(args[1]).is_none())
                .then_some(Holder::Term(args[1])),
                std::cmp::Ordering::Greater => {
                    non_const(&src, at - 1).map(|base| Holder::Delta { base, by: 1 })
                }
            }
        }
    })
}

/// That the count `app` of `seq` is that of its first `count` elements.
///
/// # Errors
/// It is longer than a sequence whose count is unrolled.
fn count_unrolled(
    (app, seq): (TermId, TermId),
    spec: SeqCount,
    count: usize,
) -> Result<Axiom, Unanswered> {
    if count > MOST_COUNT_UNROLL {
        return Err(Unknown::limit(Limit::Members).into());
    }
    Ok(Axiom::SeqCountUnroll {
        app,
        seq,
        spec,
        count,
    })
}

/// What the joined sequence `t`, or one cut at a place written, is by what
/// equality holds the sequences it reads to be, each written or joined: none
/// where it reads them so already.
fn known_as<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    t: TermId,
) -> Option<Differs> {
    let is_join = |of: TermId| matches!(store.seq_app(of), Some((SeqOp::Moves(Moving::Join), _)));
    let known_to_be = |part: TermId| {
        let is_joined = |of: &TermId| is_join(*of) && !store.unwritten_parts(*of).contains(&part);
        (held.alike(part).find(|of| store.written(*of).is_some()))
            .or_else(|| held.alike(part).find(is_joined))
    };
    match store.seq_app(t)? {
        (SeqOp::Moves(Moving::Join), _) => {}
        (SeqOp::Moves(Moving::Take | Moving::Drop), &[seq, at])
            if store.int_of(at).is_some() && !is_join(seq) && store.written(seq).is_none() =>
        {
            return known_to_be(seq).map(|join| Differs::CutJoined { cut: t, join });
        }
        _ => return None,
    }
    let mut known: Vec<(TermId, TermId)> = Vec::new();
    for part in store.unwritten_parts(t) {
        if known.iter().all(|(of, _)| *of != part) {
            known.extend(known_to_be(part).map(|is| (part, is)));
        }
    }
    let known = known.into_boxed_slice();
    (!known.is_empty() || !store.is_flat(t)).then_some(Differs::JoinedAs { seq: t, known })
}

/// Two of `stated` that the model holds true and that have the whole of `contains` hold its
/// part: it contains the whole of one, which contains that part.
fn contained_through<K: Clone + Eq + Hash>(
    held: &Reader<'_, K>,
    stated: &[Contained],
    contains: Contained,
) -> Result<Option<Differs>, Unanswered> {
    let (mut outers, mut inners) = (Vec::new(), Vec::new());
    for &one in stated {
        let (is_outer, is_inner) = (
            held.one(one.whole, contains.whole),
            held.one(one.part, contains.part),
        );
        if (is_outer || is_inner) && held.held(one.contains)? == Value::Bool(true) {
            outers.extend(is_outer.then_some(one));
            inners.extend(is_inner.then_some(one));
        }
    }
    let through = outers.into_iter().find_map(|outer| {
        let inner = inners
            .iter()
            .find(|inner| held.one(outer.part, inner.whole))?;
        Some(Differs::ContainsThrough {
            contains,
            outer,
            inner: *inner,
        })
    });
    Ok(through)
}

/// The place of a view: the term an `at` reads it by, or the int.
fn place(view: &View, at: usize) -> Holder {
    match view.places.get(&at) {
        Some(&term) => Holder::Term(term),
        None => Holder::Int(i128::try_from(at).unwrap_or(i128::MAX)),
    }
}

impl Refines for Sequences {
    type Differs = Differs;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    #[expect(clippy::too_many_lines, reason = "one pass per form of difference")]
    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<Differs>, Unanswered> {
        let mut eval = Eval::new(store, model);
        let mut out = Vec::new();
        // Each class's anchor, by its sort and elements, and the classes
        // with one value, stated after the other differences.
        let (mut met, mut alike) = (self.tied.meet(), Vec::new());
        // Each class's view, by the first term of the class.
        let mut views: HashMap<TermId, Rc<View>> = HashMap::new();
        let mut view_of = |t: TermId| -> Result<Rc<View>, Unanswered> {
            let first = held.alike(t).next().unwrap_or(t);
            if let Some(view) = views.get(&first) {
                return Ok(Rc::clone(view));
            }
            let view = Rc::new(self.view(held, t)?);
            views.insert(first, Rc::clone(&view));
            Ok(view)
        };
        for &t in &self.seqs {
            if !held.reads().term(t) {
                continue;
            }
            if store.reads_known {
                out.extend(known_as(store, held, t).filter(|one| !self.done.contains(one)));
            }
            let view = view_of(t)?;
            if let Some(one) = met.alike(view.anchor, store.sort(t), view.elements.clone())
                && held.class(one.0) != held.class(one.1)
            {
                alike.push(Differs::Extensional(one));
            }
            let (a, b) = (view.anchor, t);
            // A sequence whose length arithmetic gives otherwise than its
            // class has is its class's length.
            if a != b && length(held, t)? != Some(view.elements.len()) {
                out.push(Differs::Agree { a, b, place: None });
            }
            let Some((op, args)) = store.seq_app(t) else {
                if let Some(at) = odd_figure(store, held, t, &view.elements)? {
                    let sym = symbolic_place(store, held, t, at, &mut view_of)?;
                    let make = |place| Differs::Figure { text: t, place };
                    out.push(match sym {
                        Some(p) if !self.done.contains(&make(p)) => make(p),
                        _ => make(place(&view, at)),
                    });
                }
                continue;
            };
            let value = eval.value(t)?;
            let Some(got) = value.as_seq() else {
                continue;
            };
            if got.len() != view.elements.len() && a != b {
                out.push(Differs::Agree { a, b, place: None });
            }
            for (at, (one, other)) in got.iter().zip(&view.elements).enumerate() {
                if one == other {
                    continue;
                }
                let sym = symbolic_place(store, held, t, at, &mut view_of)?;
                let fallback = place(&view, at);
                // An element of a sequence another holds is that one's,
                // which the reads of `at` tie.
                if let Some(how) = op.moving() {
                    let op = SeqMoved {
                        t,
                        how,
                        args: args.into(),
                    };
                    let make = |p| Differs::Element {
                        op: op.clone(),
                        place: p,
                    };
                    out.push(match sym {
                        Some(p) if !self.done.contains(&make(p)) => make(p),
                        _ => make(fallback),
                    });
                }
                if a != b {
                    let make = |p| Differs::Agree {
                        a,
                        b,
                        place: Some(p),
                    };
                    out.push(match sym {
                        Some(p) if !self.done.contains(&make(p)) => make(p),
                        _ => make(fallback),
                    });
                }
            }
        }
        // An element an `at` reads that its class holds otherwise.
        for &at in &self.ats {
            if !held.reads().term(at) {
                continue;
            }
            let Some(args) = args_of(store, at) else {
                continue;
            };
            let view = view_of(args[0])?;
            let Some(place) = held.held(args[1])?.as_int() else {
                continue;
            };
            let Ok(place) = usize::try_from(place) else {
                continue;
            };
            let ((a, b), element) = ((view.anchor, args[0]), held.held(at)?);
            if view.elements.get(place).is_some_and(|one| *one != element) {
                if a != b {
                    out.push(Differs::Agree {
                        a,
                        b,
                        place: Some(Holder::Term(args[1])),
                    });
                }
                if store.written(a).is_some() {
                    // Main's search states the read at the index rebuilt;
                    // owing what is read, the read itself is named.
                    out.push(if held.reads().every() {
                        Differs::WrittenAt {
                            seq: a,
                            index: args[1],
                            at: place,
                        }
                    } else {
                        Differs::ReadAt {
                            seq: a,
                            read: at,
                            at: place,
                        }
                    });
                }
            }
        }
        for &set in &self.members {
            if !held.reads().term(set) {
                continue;
            }
            let Some(args) = args_of(store, set) else {
                continue;
            };
            let seq = args[0];
            for other in held.alike(seq) {
                if let Some((SeqOp::Flatten(_), flat_args)) = store.seq_app(other)
                    && let Some(&lists) = flat_args.first()
                {
                    let lists_view = view_of(lists)?;
                    let have = held.members(set);
                    for (idx, inner_val) in lists_view.elements.iter().enumerate() {
                        let Some(inner_items) = inner_val.as_seq() else {
                            continue;
                        };
                        if let Some(missing) = inner_items.iter().find(|v| !have.contains(v)) {
                            let sym = symbolic_place(store, held, lists, idx, &mut view_of)?;
                            let fallback = place(&lists_view, idx);
                            let idx_holder = sym.unwrap_or(fallback);
                            let x_term = self
                                .member_terms
                                .iter()
                                .copied()
                                .find(|&x| eval.value(x).ok().as_ref() == Some(missing));
                            if let Some(x) = x_term {
                                out.push(Differs::FlattenMemberIn {
                                    flat: other,
                                    lists,
                                    index: idx_holder,
                                    x,
                                });
                            }
                        }
                    }
                }
                if other != seq
                    && let Some((SeqOp::Moves(Moving::Join), join_args)) = store.seq_app(other)
                    && let &[a, b] = join_args
                {
                    out.push(Differs::JoinMembers {
                        seq,
                        join: other,
                        a,
                        b,
                    });
                }
            }
            let have = held.members(set);
            let value = eval.value(seq)?;
            let Some(elements) = value.as_seq() else {
                continue;
            };
            let view = view_of(seq)?;
            for (at, element) in elements.iter().enumerate() {
                if !have.contains(element) {
                    let sym = symbolic_place(store, held, seq, at, &mut view_of)?;
                    let fallback = place(&view, at);
                    let make = |p| Differs::Member { seq, place: p };
                    out.push(match sym {
                        Some(p) if !self.done.contains(&make(p)) => make(p),
                        _ => make(fallback),
                    });
                }
            }
        }
        // If two flattened outer lists have equal lengths in different classes,
        // tie them extensionally so congruence closes flatten(a) = flatten(b)
        // via one symbolic witness rather than unrolling at len = 1, 2, 3, ...
        let mut flatten_tied = false;
        for (i, &(_, l1)) in self.flattens.iter().enumerate() {
            for &(_, l2) in &self.flattens[i + 1..] {
                if held.class(l1) == held.class(l2)
                    || store.sort(l1) != store.sort(l2)
                    || !held.reads().term(l1)
                    || !held.reads().term(l2)
                {
                    continue;
                }
                let (v1, v2) = (view_of(l1)?, view_of(l2)?);
                if v1.elements.len() == v2.elements.len() {
                    let (x, y) = if l1 <= l2 { (l1, l2) } else { (l2, l1) };
                    let pair = Differs::Extensional(Alike(x, y));
                    if !self.done.contains(&pair) {
                        out.push(pair);
                        flatten_tied = true;
                    }
                }
            }
        }
        if !flatten_tied {
            for &(flat, lists) in &self.flattens {
                if !held.reads().term(flat) {
                    continue;
                }
                let value = eval.value(flat)?;
                let Some(got) = value.as_seq() else {
                    continue;
                };
                let view = view_of(flat)?;
                if got == view.elements.as_slice() {
                    continue;
                }
                let joins = held.alike(lists).filter(|&join| join != lists);
                let joins = joins.filter_map(|join| match store.seq_app(join) {
                    Some((SeqOp::Moves(Moving::Join), &[a, b])) => {
                        let parts = (a, b);
                        Some(Differs::FlattenJoin(FlatJoin {
                            flat,
                            lists,
                            join,
                            parts,
                        }))
                    }
                    _ => None,
                });
                let mut joins = joins.filter(|join| !self.done.contains(join));
                if let Some(join) = joins.next() {
                    out.push(join);
                } else if let Some(outer) = eval.value(lists)?.as_seq()
                    && outer.len() <= 32
                {
                    out.push(Differs::FlattenUnroll {
                        flat,
                        lists,
                        count: outer.len(),
                    });
                }
            }
        }
        for &(member, x, seq) in &self.member_checks {
            if !held.reads().term(member) || held.held(member)? != Value::Bool(true) {
                continue;
            }
            let value = eval.value(seq)?;
            let Some(elements) = value.as_seq() else {
                continue;
            };
            if !elements.contains(&eval.value(x)?) {
                out.push(Differs::NotElement(member, x, seq));
            }
        }
        for &index in &self.indexes {
            if !held.reads().term(index.index) {
                continue;
            }
            let (Some(got), Some(said)) = (
                eval.value(index.index)?.as_int(),
                held.held(index.index)?.as_int(),
            ) else {
                continue;
            };
            if got >= 0 && said != got {
                let idx = usize::try_from(got).unwrap_or(0);
                let view = view_of(index.seq)?;
                let sym = symbolic_place(store, held, index.seq, idx, &mut view_of)?;
                let fallback = place(&view, idx);
                let make = |p| {
                    if said < 0 {
                        Differs::Member {
                            seq: index.seq,
                            place: p,
                        }
                    } else {
                        Differs::First { index, place: p }
                    }
                };
                out.push(match sym {
                    Some(p) if !self.done.contains(&make(p)) => make(p),
                    _ => make(fallback),
                });
            }
        }
        for &index in &self.last_indexes {
            if !held.reads().term(index.index) {
                continue;
            }
            let (Some(got), Some(said)) = (
                eval.value(index.index)?.as_int(),
                held.held(index.index)?.as_int(),
            ) else {
                continue;
            };
            if got >= 0 && said != got {
                let idx = usize::try_from(got).unwrap_or(0);
                let view = view_of(index.seq)?;
                let sym = symbolic_place(store, held, index.seq, idx, &mut view_of)?;
                let fallback = place(&view, idx);
                let make = |p| Differs::Last { index, place: p };
                out.push(match sym {
                    Some(p) if !self.done.contains(&make(p)) => make(p),
                    _ => make(fallback),
                });
            }
        }
        for &trimmed in &self.trimmed {
            if !held.reads().term(trimmed.out) {
                continue;
            }
            let value = eval.value(trimmed.out)?;
            let Some(got) = value.as_seq() else {
                continue;
            };
            let view = view_of(trimmed.out)?;
            if got.len() > view.elements.len() {
                let last_non_x = got.len() - 1;
                let seq_view = view_of(trimmed.seq)?;
                let sym = symbolic_place(store, held, trimmed.seq, last_non_x, &mut view_of)?;
                let fallback = place(&seq_view, last_non_x);
                let make = |p| Differs::TrimEndAt { trimmed, place: p };
                out.push(match sym {
                    Some(p) if !self.done.contains(&make(p)) => make(p),
                    _ => make(fallback),
                });
            }
        }
        for &contains in &self.contains {
            if !held.reads().term(contains.contains)
                || held.held(contains.contains)? == Value::Bool(true)
            {
                continue;
            }
            let joined = held
                .alike(contains.whole)
                .find(|&join| store.is_joined_from(join, contains.part))
                .map(|join| Differs::ContainsJoined { contains, join });
            let is_new = |one: &Differs| !self.done.contains(one);
            let known = match joined.filter(is_new) {
                Some(joined) => Some(joined),
                None => contained_through(held, &self.contains, contains)?.filter(is_new),
            };
            if let Some(known) = known {
                out.push(known);
                continue;
            }
            let (whole, part) = (eval.value(contains.whole)?, eval.value(contains.part)?);
            let (Some(whole), Some(part)) = (whole.as_seq(), part.as_seq()) else {
                continue;
            };
            let from = (0..=whole.len().saturating_sub(part.len()))
                .find(|&at| whole.get(at..at + part.len()) == Some(part));
            if let (Some(at), true) = (from, part.len() <= whole.len()) {
                let sym = symbolic_place(store, held, contains.whole, at, &mut view_of)?;
                let fallback = place(&*view_of(contains.whole)?, at);
                let make = |place| Differs::ContainsAt { contains, place };
                out.push(match sym {
                    Some(p) if !self.done.contains(&make(p)) => make(p),
                    _ => make(fallback),
                });
            }
        }
        self.differs_counts(store, held, &mut eval, &mut view_of, &mut out)?;
        let mut seen = HashSet::new();
        out.retain(|one| !self.done.contains(one) && seen.insert(one.clone()));
        if out.is_empty() {
            // Prioritize sequence equalities stated in the question over
            // incidental value collisions (such as unrelated empty texts).
            let mut direct = Vec::new();
            for &(a, b) in &self.eqs {
                if held.class(a) == held.class(b) || !held.reads().term(a) || !held.reads().term(b)
                {
                    continue;
                }
                let (va, vb) = (view_of(a)?, view_of(b)?);
                if va.elements == vb.elements {
                    let (x, y) = if a <= b { (a, b) } else { (b, a) };
                    let pair = Differs::Extensional(Alike(x, y));
                    if !self.done.contains(&pair) && seen.insert(pair.clone()) {
                        direct.push(pair);
                    }
                }
            }
            if direct.is_empty() {
                alike.retain(|one| !self.done.contains(one) && seen.insert(one.clone()));
                out.extend(alike);
            } else {
                out.extend(direct);
            }
        }
        Ok(out)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        self.done.insert(differs.clone());
        Ok(vec![match differs {
            Differs::Element { op, place } => Axiom::SeqElement {
                op,
                place: place.term(store)?,
            },
            Differs::Agree { a, b, place } => Axiom::SeqAgree {
                a,
                b,
                place: place.map(|place| place.term(store)).transpose()?,
            },
            Differs::WrittenAt { seq, index, at } => Axiom::SeqWrittenAt { seq, index, at },
            Differs::ReadAt { seq, read, at } => Axiom::SeqReadAt { seq, read, at },
            Differs::Member { seq, place } => Axiom::SeqPlaced {
                seq,
                place: place.term(store)?,
            },
            Differs::NotElement(member, x, seq) => Axiom::SeqMember { member, x, seq },
            Differs::First { index, place } => Axiom::SeqIndexFirst {
                index,
                place: place.term(store)?,
            },
            Differs::Last { index, place } => Axiom::SeqLastIndexLast {
                index,
                place: place.term(store)?,
            },
            Differs::TrimEndAt { trimmed, place } => Axiom::SeqTrimEndAt {
                trimmed,
                place: place.term(store)?,
            },
            Differs::ContainsAt { contains, place } => Axiom::SeqContainsAt {
                contains,
                place: place.term(store)?,
            },
            Differs::ContainsJoined { contains, join } => {
                Axiom::SeqContainsJoined { contains, join }
            }
            Differs::ContainsThrough {
                contains,
                outer,
                inner,
            } => Axiom::SeqContainsThrough {
                contains,
                outer,
                inner,
            },
            Differs::Figure { text, place } => Axiom::DecimalFigure {
                text,
                place: place.term(store)?,
            },
            Differs::FlattenJoin(join) => Axiom::SeqFlattenJoin(join),
            Differs::FlattenUnroll { flat, lists, count } => {
                Axiom::SeqFlattenUnroll { flat, lists, count }
            }
            Differs::FlattenMemberIn {
                flat,
                lists,
                index,
                x,
            } => Axiom::SeqFlattenMemberIn {
                flat,
                lists,
                index: index.term(store)?,
                x,
            },
            Differs::JoinMembers { seq, join, a, b } => Axiom::SeqJoinMembers { seq, join, a, b },
            Differs::CountListed { spec, seq, listed } => {
                Axiom::SeqCountListed { spec, seq, listed }
            }
            Differs::CountMoved { spec, seq, op } => Axiom::SeqCountMoved { spec, seq, op },
            Differs::CountWitness {
                app,
                seq,
                spec,
                positive,
            } => Axiom::SeqCountWitness {
                app,
                seq,
                spec,
                positive,
            },
            Differs::CountAt {
                app,
                seq,
                place,
                spec,
                positive,
            } => Axiom::SeqCountAt {
                app,
                seq,
                place: place.term(store)?,
                spec,
                positive,
            },
            Differs::CountUnroll {
                app,
                seq,
                spec,
                count,
            } => count_unrolled((app, seq), spec, count)?,
            Differs::JoinedAs { seq, known } => Axiom::SeqJoinedAs { seq, known },
            Differs::CutJoined { cut, join } => Axiom::SeqCutJoined { cut, join },
            Differs::Extensional(alike) => {
                let Alike(a, b) = self.tied.tie(alike);
                Axiom::SeqExtensional(a, b)
            }
        }])
    }
}
