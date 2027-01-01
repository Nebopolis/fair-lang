//! Iterative, canonicalized anti-theatre term analyses: structural equality,
//! constant folding, constant-output `match` detection, tautology/contradiction
//! detection, and literal-only rule scanning.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use fair_base::Parts as _;
use fair_lang_base::Rational;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{FieldId, RecordId, UnitId, VariantId};
use fair_types::kind::TyId;

use crate::Op;
use crate::called::Callee;
use crate::forms::{
    Atom, Binder, Constructed, Domain, FieldSource, Form, Kept, LocalId, MemberIn, NumberLit,
    Operation, Pat, PatId, PatNum, PlaceRoot, TermId, Test, TypeArg, Written,
};
use crate::handles::{TermRef, Terms};
use crate::ops::{Arith, Binding, Logic, Ordered, SetMade};

/// Ordered key for `Constructed` so `ConstVal` can live inside a `BTreeSet`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum ConstConstructed {
    Variant(VariantId),
    Record(RecordId),
}

impl From<Constructed> for ConstConstructed {
    fn from(c: Constructed) -> Self {
        match c {
            Constructed::Variant(v) => ConstConstructed::Variant(v),
            Constructed::Record(r) => ConstConstructed::Record(r),
        }
    }
}

/// Normalized constant value folded bottom-up without recursion.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum ConstVal {
    Bool(bool),
    Num(Rational, Option<UnitId>),
    Text(Box<str>),
    None,
    List(Vec<ConstVal>),
    Set(BTreeSet<ConstVal>),
    Map(BTreeMap<ConstVal, ConstVal>),
    Tuple(Vec<ConstVal>),
    Make {
        of: ConstConstructed,
        fields: Vec<(FieldId, Option<ConstVal>)>,
    },
}

/// Canonical structural key for a pattern, using already-interned child IDs.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum CanonPat {
    Wild,
    Bind(LocalId),
    Any(Vec<u32>),
    Arm(Constructed, Vec<(FieldId, u32)>),
    Value(u32),
    Written(Written<Kept>),
    Number(PatNum, Option<PatNum>),
    InType(Option<LocalId>, TyId),
    List(Vec<u32>, Option<u32>),
    Tuple(Vec<u32>),
    Opaque(PatId),
}

/// Canonical structural key for a field source in `Operation::Make`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum CanonFieldSource {
    Given(u32),
    Spread(usize, FieldId),
    Default,
    Inherited,
}

/// Canonical structural key for `Operation::Member`'s domain.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum CanonMemberIn {
    Collection(u32),
    Type(TyId),
    Range(u32, u32),
}

/// Canonical root for `Form::Primed`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum CanonPlaceRoot {
    Local(LocalId),
    Held(StatePlace),
}

/// Canonical structural key for a core term, normalizing commutative binary ops
/// by sorting child canonical IDs so structural equality is `O(1)` without
/// exponential backtracking.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum CanonTerm {
    Known(Written<Kept>),
    Local(LocalId),
    Held(StatePlace),
    Atom(Atom),
    Primed(CanonPlaceRoot, Vec<FieldId>),
    Gave(u32),
    Call(Callee, Vec<TypeArg<Kept>>, Vec<u32>),
    Computed(Op, Vec<TypeArg<Kept>>, Vec<u32>),
    Field(FieldId, u32),
    TupleIndex(usize, u32),
    ArmField(Vec<FieldId>, u32),
    Neg(fair_types::num::NumKind, u32),
    Not(u32),
    Equal(u32, u32),
    Logic(Logic, u32, u32),
    Order(Ordered, u32, u32),
    Arith(Arith, u32, u32),
    SetOp(SetMade, u32, u32),
    Subset(u32, u32),
    Concat(u32, u32),
    Range(u32, u32),
    Fill(u32, u32),
    List(Vec<u32>),
    Set(Vec<u32>),
    Map(Vec<(u32, u32)>),
    Tuple(Vec<u32>),
    Make(Constructed, Vec<u32>, Vec<(FieldId, CanonFieldSource)>),
    Member(u32, CanonMemberIn),
    Takes(Vec<(u32, u32)>),
    Opaque(usize, TermId),
}

/// Interner assigning each structurally equivalent term/pattern a unique `u32` ID.
struct CanonTable {
    terms: HashMap<CanonTerm, u32>,
    pats: HashMap<CanonPat, u32>,
    next_term: u32,
    next_pat: u32,
    /// A local read as another, so a term over one bound local matches a term over another.
    renamed: Option<(LocalId, LocalId)>,
}

impl CanonTable {
    fn new() -> Self {
        Self {
            terms: HashMap::new(),
            pats: HashMap::new(),
            next_term: 0,
            next_pat: 0,
            renamed: None,
        }
    }

    fn local(&self, local: LocalId) -> LocalId {
        match self.renamed {
            Some((from, to)) if from == local => to,
            _ => local,
        }
    }

    fn intern_term(&mut self, key: CanonTerm) -> u32 {
        if let Some(&id) = self.terms.get(&key) {
            return id;
        }
        let id = self.next_term;
        self.next_term += 1;
        self.terms.insert(key, id);
        id
    }

    fn intern_pat(&mut self, key: CanonPat) -> u32 {
        if let Some(&id) = self.pats.get(&key) {
            return id;
        }
        let id = self.next_pat;
        self.next_pat += 1;
        self.pats.insert(key, id);
        id
    }

    fn canon_pat_iterative(
        &mut self,
        body: &Terms,
        root_pat: PatId,
        term_ids: &[Option<u32>],
        pat_cache: &mut [Option<u32>],
    ) -> u32 {
        if let Some(id) = pat_cache[root_pat.0.index()] {
            return id;
        }
        let mut stack = vec![(root_pat, false)];
        while let Some((pid, expanded)) = stack.pop() {
            if pat_cache[pid.0.index()].is_some() {
                continue;
            }
            if !expanded {
                stack.push((pid, true));
                match &body.pats.get(pid.0).kind {
                    Pat::Any(xs) | Pat::Test(Test::Tuple(xs), _) => {
                        for &x in xs.iter().rev() {
                            stack.push((x, false));
                        }
                    }
                    Pat::Test(Test::Arm(_, fields), _) => {
                        for &(_, p) in fields.iter().rev() {
                            stack.push((p, false));
                        }
                    }
                    Pat::Test(Test::List(xs, rest), _) => {
                        if let Some(r) = rest {
                            stack.push((*r, false));
                        }
                        for &x in xs.iter().rev() {
                            stack.push((x, false));
                        }
                    }
                    Pat::Wild | Pat::Bind(_) | Pat::Error(_) | Pat::Test(_, _) => {}
                }
                continue;
            }
            let key = match &body.pats.get(pid.0).kind {
                Pat::Wild => CanonPat::Wild,
                Pat::Bind(l) => CanonPat::Bind(*l),
                Pat::Any(xs) => CanonPat::Any(
                    xs.iter()
                        .map(|x| pat_cache[x.0.index()].unwrap_or(u32::MAX))
                        .collect(),
                ),
                Pat::Test(test, _) => match test {
                    Test::Arm(c, fields) => CanonPat::Arm(
                        *c,
                        fields
                            .iter()
                            .map(|(f, p)| (*f, pat_cache[p.0.index()].unwrap_or(u32::MAX)))
                            .collect(),
                    ),
                    Test::Value(t) => CanonPat::Value(term_ids[t.0.index()].unwrap_or(u32::MAX)),
                    Test::Written(w) => CanonPat::Written(w.clone()),
                    Test::Number(a, b) => CanonPat::Number(*a, *b),
                    Test::InType(l, ty) => CanonPat::InType(*l, *ty),
                    Test::List(xs, rest) => CanonPat::List(
                        xs.iter()
                            .map(|x| pat_cache[x.0.index()].unwrap_or(u32::MAX))
                            .collect(),
                        rest.map(|r| pat_cache[r.0.index()].unwrap_or(u32::MAX)),
                    ),
                    Test::Tuple(xs) => CanonPat::Tuple(
                        xs.iter()
                            .map(|x| pat_cache[x.0.index()].unwrap_or(u32::MAX))
                            .collect(),
                    ),
                },
                Pat::Error(_) => CanonPat::Opaque(pid),
            };
            let cid = self.intern_pat(key);
            pat_cache[pid.0.index()] = Some(cid);
        }
        pat_cache[root_pat.0.index()].unwrap_or(u32::MAX)
    }

    fn intern_subgraph(
        &mut self,
        body: &Terms,
        body_tag: usize,
        order: &[TermId],
    ) -> Vec<Option<u32>> {
        let mut ids: Vec<Option<u32>> = vec![None; body.arena.next()];
        let mut pat_cache: Vec<Option<u32>> = vec![None; body.pats.next()];
        for &tid in order {
            let cid = self.canon_one(body, body_tag, tid, &ids, &mut pat_cache);
            ids[tid.0.index()] = Some(cid);
        }
        ids
    }

    fn canon_one(
        &mut self,
        body: &Terms,
        body_tag: usize,
        tid: TermId,
        ids: &[Option<u32>],
        pat_cache: &mut [Option<u32>],
    ) -> u32 {
        let get = |t: TermId| ids[t.0.index()].unwrap_or(u32::MAX);
        match &body.arena.get(tid.0).kind {
            Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) => get(*of),
            Form::Known(w) => self.intern_term(CanonTerm::Known(w.clone())),
            Form::Local(l) => self.intern_term(CanonTerm::Local(self.local(*l))),
            Form::Held(h) => self.intern_term(CanonTerm::Held(*h)),
            Form::Atom(a) => self.intern_term(CanonTerm::Atom(*a)),
            Form::Primed(p) => {
                let root = match p.root {
                    PlaceRoot::Local(l) => CanonPlaceRoot::Local(self.local(l)),
                    PlaceRoot::Held(h) => CanonPlaceRoot::Held(h),
                };
                self.intern_term(CanonTerm::Primed(root, p.fields.clone()))
            }
            Form::Gave(x) => self.intern_term(CanonTerm::Gave(get(*x))),
            Form::Call(c, tys, args) => self.intern_term(CanonTerm::Call(
                *c,
                tys.to_vec(),
                args.iter().map(|a| get(*a)).collect(),
            )),
            Form::Computed(op, tys, args) => self.intern_term(CanonTerm::Computed(
                *op,
                tys.to_vec(),
                args.iter().map(|a| get(*a)).collect(),
            )),
            Form::Op(op) => self.canon_op(op, body_tag, tid, ids),
            Form::Takes(pairs) => {
                let canon_pairs = pairs
                    .iter()
                    .map(|(e, p)| (get(*e), self.canon_pat_iterative(body, *p, ids, pat_cache)))
                    .collect();
                self.intern_term(CanonTerm::Takes(canon_pairs))
            }
            Form::Binder(_)
            | Form::Match(..)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => self.intern_term(CanonTerm::Opaque(body_tag, tid)),
        }
    }

    fn canon_op(
        &mut self,
        op: &Operation<Kept>,
        body_tag: usize,
        tid: TermId,
        ids: &[Option<u32>],
    ) -> u32 {
        let get = |t: TermId| ids[t.0.index()].unwrap_or(u32::MAX);
        let sorted = |a: TermId, b: TermId| {
            let (ca, cb) = (get(a), get(b));
            if ca <= cb { (ca, cb) } else { (cb, ca) }
        };
        let key = match op {
            Operation::Field(f, x) => CanonTerm::Field(*f, get(*x)),
            Operation::TupleIndex(idx, x) => CanonTerm::TupleIndex(*idx, get(*x)),
            Operation::ArmField(fs, x) => CanonTerm::ArmField(fs.to_vec(), get(*x)),
            Operation::Neg(k, x) => CanonTerm::Neg(*k, get(*x)),
            Operation::Not { of, .. } => CanonTerm::Not(get(*of)),
            Operation::Equal(_, _, [a, b]) => {
                let (x, y) = sorted(*a, *b);
                CanonTerm::Equal(x, y)
            }
            Operation::Logic(logic, [lhs, rhs]) => {
                let (left, right) = if matches!(logic, Logic::And | Logic::Or | Logic::Iff) {
                    sorted(*lhs, *rhs)
                } else {
                    (get(*lhs), get(*rhs))
                };
                CanonTerm::Logic(*logic, left, right)
            }
            Operation::Order(o, _, [a, b]) => CanonTerm::Order(*o, get(*a), get(*b)),
            Operation::Arith(a_op, _, [a, b]) => CanonTerm::Arith(*a_op, get(*a), get(*b)),
            Operation::SetOp(s, [a, b]) => CanonTerm::SetOp(*s, get(*a), get(*b)),
            Operation::Subset([a, b]) => CanonTerm::Subset(get(*a), get(*b)),
            Operation::Concat([a, b]) => CanonTerm::Concat(get(*a), get(*b)),
            Operation::Range([a, b]) => CanonTerm::Range(get(*a), get(*b)),
            Operation::Fill([a, b]) => CanonTerm::Fill(get(*a), get(*b)),
            Operation::List(xs) => CanonTerm::List(xs.iter().map(|x| get(*x)).collect()),
            Operation::Set(xs) => CanonTerm::Set(xs.iter().map(|x| get(*x)).collect()),
            Operation::Map(xs) => {
                CanonTerm::Map(xs.iter().map(|(k, v)| (get(*k), get(*v))).collect())
            }
            Operation::Tuple(xs) => CanonTerm::Tuple(xs.iter().map(|x| get(*x)).collect()),
            Operation::Make {
                of,
                spreads,
                fields,
            } => CanonTerm::Make(
                *of,
                spreads.iter().map(|s| get(*s)).collect(),
                fields
                    .iter()
                    .map(|(f, src)| {
                        let csrc = match src {
                            FieldSource::Given { term, .. } => CanonFieldSource::Given(get(*term)),
                            FieldSource::Spread { spread, field } => {
                                CanonFieldSource::Spread(*spread, *field)
                            }
                            FieldSource::Default => CanonFieldSource::Default,
                            FieldSource::Inherited(_) => CanonFieldSource::Inherited,
                        };
                        (*f, csrc)
                    })
                    .collect(),
            ),
            Operation::Member { elem, of, .. } => {
                let cm = match of {
                    MemberIn::Collection(c, _) => CanonMemberIn::Collection(get(*c)),
                    MemberIn::Type(ty, _) => CanonMemberIn::Type(*ty),
                    MemberIn::Range(r) => CanonMemberIn::Range(get(r.low), get(r.high)),
                };
                CanonTerm::Member(get(*elem), cm)
            }
            Operation::Coerce(_, of) => return get(*of),
        };
        let _ = (body_tag, tid);
        self.intern_term(key)
    }
}

/// Collects direct child `TermId`s of `tid`, including any `Test::Value` terms inside patterns.
fn direct_children(body: &Terms, tid: TermId, out: &mut Vec<TermId>) {
    let kind = &body.arena.get(tid.0).kind;
    if matches!(kind, Form::Error(..)) {
        return;
    }
    let parts: Vec<TermId> = kind.all_parts();
    out.extend(parts);
    let mut pat_stack: Vec<PatId> = Vec::new();
    match kind {
        Form::Takes(pairs) => {
            for &(_, p) in pairs {
                pat_stack.push(p);
            }
        }
        Form::Match(_, arms) => {
            for arm in arms {
                for &p in &arm.pats {
                    pat_stack.push(p);
                }
            }
        }
        _ => {}
    }
    while let Some(pid) = pat_stack.pop() {
        match &body.pats.get(pid.0).kind {
            Pat::Test(Test::Value(t), _) => out.push(*t),
            Pat::Any(xs) => pat_stack.extend(xs.iter().copied()),
            Pat::Test(Test::Arm(_, fields), _) => {
                pat_stack.extend(fields.iter().map(|(_, p)| *p));
            }
            Pat::Test(Test::List(xs, rest), _) => {
                pat_stack.extend(xs.iter().copied());
                if let Some(r) = rest {
                    pat_stack.push(*r);
                }
            }
            Pat::Test(Test::Tuple(xs), _) => {
                pat_stack.extend(xs.iter().copied());
            }
            Pat::Wild | Pat::Bind(_) | Pat::Error(_) | Pat::Test(_, _) => {}
        }
    }
}

/// Iterative post-order traversal of every `TermId` reachable from `root`.
pub(crate) fn post_order(body: &Terms, root: TermId) -> Vec<TermId> {
    let n = body.arena.next();
    let mut visited = vec![false; n];
    let mut emitted = vec![false; n];
    let mut order = Vec::new();
    let mut stack = vec![(root, false)];
    let mut scratch = Vec::new();
    while let Some((tid, expanded)) = stack.pop() {
        let idx = tid.0.index();
        if expanded {
            if !emitted[idx] {
                emitted[idx] = true;
                order.push(tid);
            }
            continue;
        }
        if visited[idx] {
            continue;
        }
        visited[idx] = true;
        stack.push((tid, true));
        scratch.clear();
        direct_children(body, tid, &mut scratch);
        for &child in scratch.iter().rev() {
            if !visited[child.0.index()] {
                stack.push((child, false));
            }
        }
    }
    order
}

/// Iterative structural equality using bottom-up canonical interning (handles
/// commutative binary ops in `O(N)` with zero call-stack recursion).
pub(crate) fn structurally_eq(a: TermRef<'_>, b: TermRef<'_>) -> bool {
    let (a, b) = (peel_id(a.body(), a.id), peel_id(b.body(), b.id));
    if a.1 == b.1 && std::ptr::eq(a.0, b.0) {
        return true;
    }
    let mut table = CanonTable::new();
    let order_a = post_order(a.0, a.1);
    let ids_a = table.intern_subgraph(a.0, 0, &order_a);
    let cid_a = ids_a[a.1.0.index()];
    if std::ptr::eq(a.0, b.0) {
        let order_b = post_order(b.0, b.1);
        let mut ids_b = ids_a;
        let mut pat_cache: Vec<Option<u32>> = vec![None; b.0.pats.next()];
        for &tid in &order_b {
            if ids_b[tid.0.index()].is_none() {
                let cid = table.canon_one(b.0, 0, tid, &ids_b, &mut pat_cache);
                ids_b[tid.0.index()] = Some(cid);
            }
        }
        return cid_a == ids_b[b.1.0.index()];
    }
    let order_b = post_order(b.0, b.1);
    let ids_b = table.intern_subgraph(b.0, 1, &order_b);
    cid_a == ids_b[b.1.0.index()]
}

/// Whether `a` and `b` are structurally identical where `b` reads `from` as `a` reads `to`.
pub(crate) fn structurally_eq_renaming(
    a: TermRef<'_>,
    b: TermRef<'_>,
    from: LocalId,
    to: LocalId,
) -> bool {
    let (a, b) = (peel_id(a.body(), a.id), peel_id(b.body(), b.id));
    let mut table = CanonTable::new();
    let ids_a = table.intern_subgraph(a.0, 0, &post_order(a.0, a.1));
    table.renamed = Some((from, to));
    let ids_b = table.intern_subgraph(b.0, 1, &post_order(b.0, b.1));
    ids_a[a.1.0.index()] == ids_b[b.1.0.index()]
}

/// Peels `Narrowed` and `Coerce` iteratively.
fn peel_id(body: &Terms, mut id: TermId) -> (&Terms, TermId) {
    loop {
        match &body.arena.get(id.0).kind {
            Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) => id = *of,
            _ => return (body, id),
        }
    }
}

/// Strips `Narrowed`, `Coerce`, and `Not` iteratively, returning `(inner_id, parity)`.
fn strip_not(body: &Terms, mut id: TermId) -> (TermId, bool) {
    let mut negated = false;
    loop {
        match &body.arena.get(id.0).kind {
            Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) => id = *of,
            Form::Op(Operation::Not { of, .. }) => {
                negated = !negated;
                id = *of;
            }
            _ => return (id, negated),
        }
    }
}

/// Whether `arm` is an unconditional wildcard/binding arm (no guard, only `_` or `@x` pats).
fn is_unconditional_wild_arm(body: &Terms, arm: &crate::forms::Arm<Kept>) -> bool {
    arm.when.is_none()
        && arm
            .pats
            .iter()
            .all(|p| matches!(body.pats.get(p.0).kind, Pat::Wild | Pat::Bind(_)))
}

/// Folds constant literal values bottom-up over `order`.
fn fold_constants(body: &Terms, order: &[TermId]) -> Vec<Option<ConstVal>> {
    let mut vals: Vec<Option<ConstVal>> = vec![None; body.arena.next()];
    for &tid in order {
        let folded = fold_one(body, tid, &vals);
        vals[tid.0.index()] = folded;
    }
    vals
}

fn fold_arith(op: Arith, a: &ConstVal, b: &ConstVal) -> Option<ConstVal> {
    let (ConstVal::Num(ra, ua), ConstVal::Num(rb, ub)) = (a, b) else {
        return None;
    };
    match op {
        Arith::Add if ua == ub => ra.checked_add(*rb).ok().map(|r| ConstVal::Num(r, *ua)),
        Arith::Sub if ua == ub => ra.checked_sub(*rb).ok().map(|r| ConstVal::Num(r, *ua)),
        Arith::Mul if ua.is_none() || ub.is_none() => ra
            .checked_mul(*rb)
            .ok()
            .map(|r| ConstVal::Num(r, (*ua).or(*ub))),
        Arith::Div if ub.is_none() || ua == ub => {
            let unit = if ua == ub { None } else { *ua };
            ra.checked_div(*rb).ok().map(|r| ConstVal::Num(r, unit))
        }
        Arith::Add | Arith::Sub | Arith::Mul | Arith::Div => None,
    }
}

fn fold_make(
    of: Constructed,
    fields: &[(FieldId, FieldSource<Kept>)],
    vals: &[Option<ConstVal>],
) -> Option<ConstVal> {
    let mut out = Vec::with_capacity(fields.len());
    for (fid, src) in fields {
        match src {
            FieldSource::Given { term, .. } => {
                out.push((*fid, Some(vals[term.0.index()].as_ref()?.clone())));
            }
            FieldSource::Default => out.push((*fid, None)),
            FieldSource::Spread { .. } | FieldSource::Inherited(_) => return None,
        }
    }
    Some(ConstVal::Make {
        of: ConstConstructed::from(of),
        fields: out,
    })
}

fn fold_op(op: &Operation<Kept>, vals: &[Option<ConstVal>]) -> Option<ConstVal> {
    let get = |t: TermId| vals[t.0.index()].as_ref();
    match op {
        Operation::Coerce(_, of) => get(*of).cloned(),
        Operation::Not { of, .. } => match get(*of)? {
            ConstVal::Bool(b) => Some(ConstVal::Bool(!b)),
            _ => None,
        },
        Operation::Neg(_, of) => match get(*of)? {
            ConstVal::Num(r, u) => r.checked_neg().ok().map(|neg| ConstVal::Num(neg, *u)),
            _ => None,
        },
        Operation::Arith(a_op, _, [a, b]) => fold_arith(*a_op, get(*a)?, get(*b)?),
        Operation::Concat([a, b]) => match (get(*a)?, get(*b)?) {
            (ConstVal::Text(sa), ConstVal::Text(sb)) => {
                let mut joined = String::with_capacity(sa.len() + sb.len());
                joined.push_str(sa);
                joined.push_str(sb);
                Some(ConstVal::Text(joined.into_boxed_str()))
            }
            (ConstVal::List(la), ConstVal::List(lb)) => {
                let mut joined = la.clone();
                joined.extend(lb.iter().cloned());
                Some(ConstVal::List(joined))
            }
            _ => None,
        },
        Operation::Logic(l, [a, b]) => match (get(*a)?, get(*b)?) {
            (ConstVal::Bool(ba), ConstVal::Bool(bb)) => Some(ConstVal::Bool(match l {
                Logic::And => *ba && *bb,
                Logic::Or => *ba || *bb,
                Logic::Implies => !*ba || *bb,
                Logic::Iff => ba == bb,
            })),
            _ => None,
        },
        Operation::Equal(_, _, [a, b]) => {
            let (va, vb) = (get(*a)?, get(*b)?);
            if let (ConstVal::Num(_, ua), ConstVal::Num(_, ub)) = (va, vb)
                && ua != ub
            {
                return None;
            }
            Some(ConstVal::Bool(va == vb))
        }
        Operation::Order(o, _, [a, b]) => match (get(*a)?, get(*b)?) {
            (ConstVal::Num(ra, ua), ConstVal::Num(rb, ub)) if ua == ub => {
                Some(ConstVal::Bool(match o {
                    Ordered::Less => ra < rb,
                    Ordered::AtMost => ra <= rb,
                    Ordered::Greater => ra > rb,
                    Ordered::AtLeast => ra >= rb,
                }))
            }
            _ => None,
        },
        Operation::List(xs) => xs
            .iter()
            .map(|x| get(*x).cloned())
            .collect::<Option<Vec<_>>>()
            .map(ConstVal::List),
        Operation::Set(xs) => xs
            .iter()
            .map(|x| get(*x).cloned())
            .collect::<Option<BTreeSet<_>>>()
            .map(ConstVal::Set),
        Operation::Map(xs) => {
            let mut out = BTreeMap::new();
            for (k, v) in xs {
                out.insert(get(*k)?.clone(), get(*v)?.clone());
            }
            Some(ConstVal::Map(out))
        }
        Operation::Tuple(xs) => xs
            .iter()
            .map(|x| get(*x).cloned())
            .collect::<Option<Vec<_>>>()
            .map(ConstVal::Tuple),
        Operation::TupleIndex(idx, of) => match get(*of)? {
            ConstVal::Tuple(xs) => xs.get(*idx).cloned(),
            _ => None,
        },
        Operation::SetOp(s, [a, b]) => match (get(*a)?, get(*b)?) {
            (ConstVal::Set(sa), ConstVal::Set(sb)) => Some(ConstVal::Set(match s {
                SetMade::Union => sa.union(sb).cloned().collect(),
                SetMade::Inter => sa.intersection(sb).cloned().collect(),
                SetMade::Without => sa.difference(sb).cloned().collect(),
            })),
            _ => None,
        },
        Operation::Make {
            of,
            spreads,
            fields,
        } if spreads.is_empty() => fold_make(*of, fields, vals),
        _ => None,
    }
}

fn fold_one(body: &Terms, tid: TermId, vals: &[Option<ConstVal>]) -> Option<ConstVal> {
    match &body.arena.get(tid.0).kind {
        Form::Narrowed(of) => vals[of.0.index()].clone(),
        Form::Known(w) => match w {
            Written::Truth(b) => Some(ConstVal::Bool(*b)),
            Written::Number(NumberLit { value, unit }) => Rational::try_from(*value)
                .ok()
                .map(|r| ConstVal::Num(r, *unit)),
            Written::Text(s) => Some(ConstVal::Text(s.clone())),
            Written::None => Some(ConstVal::None),
            Written::EmptyMap => Some(ConstVal::Map(BTreeMap::new())),
            Written::Template(_)
            | Written::Name(_)
            | Written::Member(_)
            | Written::Type(_)
            | Written::Check(_) => None,
        },
        Form::Op(op) => fold_op(op, vals),
        Form::Match(_, arms) if !arms.is_empty() => {
            let first = vals[arms[0].value.0.index()].as_ref()?;
            arms[1..]
                .iter()
                .all(|arm| vals[arm.value.0.index()].as_ref() == Some(first))
                .then(|| first.clone())
        }
        _ => None,
    }
}

/// Checks whether a `Match` term has all arms returning the exact same folded constant value.
fn match_is_constant_output(
    body: &Terms,
    arms: &[crate::forms::Arm<Kept>],
    vals: &[Option<ConstVal>],
) -> bool {
    if arms.is_empty() {
        return false;
    }
    if arms.len() == 1 && !is_unconditional_wild_arm(body, &arms[0]) {
        return false;
    }
    let Some(first) = vals[arms[0].value.0.index()].as_ref() else {
        return false;
    };
    arms[1..]
        .iter()
        .all(|arm| vals[arm.value.0.index()].as_ref() == Some(first))
}

/// Whether `root` or any subexpression under `root` is a constant-output `match`
/// (2+ arms or unconditional wildcard arm where every arm folds to the exact same constant).
pub(crate) fn has_constant_output_match(term: TermRef<'_>) -> bool {
    let body = term.body();
    let order = post_order(body, term.id);
    let vals = fold_constants(body, &order);
    order.iter().any(|&tid| {
        matches!(
            &body.arena.get(tid.0).kind,
            Form::Match(_, arms) if match_is_constant_output(body, arms, &vals)
        )
    })
}

/// Iterative check for complementary literals `(p, ¬p)` in a flattened disjunction
/// (`Or` / `Implies` / De Morgan `¬And`) using canonical `u32` term IDs (`O(k log k)`).
fn has_complementary_disjuncts(body: &Terms, root: TermId, canon: &[Option<u32>]) -> bool {
    let mut pos = BTreeSet::new();
    let mut neg = BTreeSet::new();
    let mut stack = vec![(root, false)];
    while let Some((tid, negated)) = stack.pop() {
        let (_, t) = peel_id(body, tid);
        match &body.arena.get(t.0).kind {
            Form::Op(Operation::Not { of, .. }) => {
                stack.push((*of, !negated));
            }
            Form::Op(Operation::Logic(Logic::Or, [a, b])) if !negated => {
                stack.push((*b, false));
                stack.push((*a, false));
            }
            Form::Op(Operation::Logic(Logic::Implies, [a, b])) if !negated => {
                stack.push((*b, false));
                stack.push((*a, true));
            }
            Form::Op(Operation::Logic(Logic::And, [a, b])) if negated => {
                stack.push((*b, true));
                stack.push((*a, true));
            }
            _ => {
                let Some(cid) = canon[t.0.index()] else {
                    continue;
                };
                if negated {
                    if pos.contains(&cid) {
                        return true;
                    }
                    neg.insert(cid);
                } else {
                    if neg.contains(&cid) {
                        return true;
                    }
                    pos.insert(cid);
                }
            }
        }
    }
    false
}

/// Iterative check for complementary literals `(p, ¬p)` in a flattened conjunction
/// (`And` / De Morgan `¬Or` / `¬Implies`) using canonical `u32` term IDs (`O(k log k)`).
fn has_complementary_conjuncts(body: &Terms, root: TermId, canon: &[Option<u32>]) -> bool {
    let mut pos = BTreeSet::new();
    let mut neg = BTreeSet::new();
    let mut stack = vec![(root, false)];
    while let Some((tid, negated)) = stack.pop() {
        let (_, t) = peel_id(body, tid);
        match &body.arena.get(t.0).kind {
            Form::Op(Operation::Not { of, .. }) => {
                stack.push((*of, !negated));
            }
            Form::Op(Operation::Logic(Logic::And, [a, b])) if !negated => {
                stack.push((*b, false));
                stack.push((*a, false));
            }
            Form::Op(Operation::Logic(Logic::Or, [a, b])) if negated => {
                stack.push((*b, true));
                stack.push((*a, true));
            }
            Form::Op(Operation::Logic(Logic::Implies, [a, b])) if negated => {
                stack.push((*b, true));
                stack.push((*a, false));
            }
            _ => {
                let Some(cid) = canon[t.0.index()] else {
                    continue;
                };
                if negated {
                    if pos.contains(&cid) {
                        return true;
                    }
                    neg.insert(cid);
                } else {
                    if neg.contains(&cid) {
                        return true;
                    }
                    pos.insert(cid);
                }
            }
        }
    }
    false
}

/// Computes `truth[tid] = Some(true)` (tautology) / `Some(false)` (contradiction) / `None`
/// bottom-up in a single `O(N log N)` pass over `order` (flattening only maximal chains).
fn compute_truth_table(body: &Terms, order: &[TermId], canon: &[Option<u32>]) -> Vec<Option<bool>> {
    let n = body.arena.next();
    let mut in_disj_chain = vec![false; n];
    let mut in_conj_chain = vec![false; n];
    for &tid in order {
        match &body.arena.get(tid.0).kind {
            Form::Op(Operation::Logic(Logic::Or, [a, b])) => {
                in_disj_chain[peel_id(body, *a).1.0.index()] = true;
                in_disj_chain[peel_id(body, *b).1.0.index()] = true;
            }
            Form::Op(Operation::Logic(Logic::Implies, [_, b])) => {
                in_disj_chain[peel_id(body, *b).1.0.index()] = true;
            }
            Form::Op(Operation::Logic(Logic::And, [a, b])) => {
                in_conj_chain[peel_id(body, *a).1.0.index()] = true;
                in_conj_chain[peel_id(body, *b).1.0.index()] = true;
            }
            _ => {}
        }
    }

    let mut truth: Vec<Option<bool>> = vec![None; n];
    for &tid in order {
        let val = eval_truth_one(body, tid, canon, &truth, &in_disj_chain, &in_conj_chain);
        truth[tid.0.index()] = val;
    }
    truth
}

fn eval_truth_one(
    body: &Terms,
    tid: TermId,
    canon: &[Option<u32>],
    truth: &[Option<bool>],
    in_disj_chain: &[bool],
    in_conj_chain: &[bool],
) -> Option<bool> {
    let same_canon = |a: TermId, b: TermId| {
        canon[a.0.index()].is_some() && canon[a.0.index()] == canon[b.0.index()]
    };
    let opposite_bool = |a: TermId, b: TermId| {
        let (ia, na) = strip_not(body, a);
        let (ib, nb) = strip_not(body, b);
        na != nb && same_canon(ia, ib)
    };
    match &body.arena.get(tid.0).kind {
        Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) => truth[of.0.index()],
        Form::Known(Written::Truth(b)) => Some(*b),
        Form::Op(Operation::Not { of, .. }) => truth[of.0.index()].map(|b| !b),
        Form::Op(Operation::Equal(_, _, [a, b]) | Operation::Logic(Logic::Iff, [a, b])) => {
            if same_canon(*a, *b) {
                Some(true)
            } else if opposite_bool(*a, *b) {
                Some(false)
            } else if let (Some(ta), Some(tb)) = (truth[a.0.index()], truth[b.0.index()]) {
                Some(ta == tb)
            } else {
                None
            }
        }
        Form::Op(Operation::Order(o, _, [a, b])) => same_canon(*a, *b).then_some(!o.strict()),
        Form::Op(Operation::Subset([a, b])) => same_canon(*a, *b).then_some(true),
        Form::Op(Operation::Logic(Logic::And, [a, b])) => {
            let (ta, tb) = (truth[a.0.index()], truth[b.0.index()]);
            if ta == Some(false) || tb == Some(false) {
                Some(false)
            } else if ta == Some(true) && tb == Some(true) {
                Some(true)
            } else if !in_conj_chain[tid.0.index()] && has_complementary_conjuncts(body, tid, canon)
            {
                Some(false)
            } else {
                None
            }
        }
        Form::Op(Operation::Logic(Logic::Or, [a, b])) => {
            let (ta, tb) = (truth[a.0.index()], truth[b.0.index()]);
            if ta == Some(true) || tb == Some(true) {
                Some(true)
            } else if ta == Some(false) && tb == Some(false) {
                Some(false)
            } else if !in_disj_chain[tid.0.index()] && has_complementary_disjuncts(body, tid, canon)
            {
                Some(true)
            } else {
                None
            }
        }
        Form::Op(Operation::Logic(Logic::Implies, [a, b])) => {
            let (ta, tb) = (truth[a.0.index()], truth[b.0.index()]);
            if ta == Some(false) || tb == Some(true) {
                Some(true)
            } else if ta == Some(true) && tb == Some(false) {
                Some(false)
            } else if !in_disj_chain[tid.0.index()] && has_complementary_disjuncts(body, tid, canon)
            {
                Some(true)
            } else {
                None
            }
        }
        Form::Match(_, arms) if !arms.is_empty() => {
            if arms
                .iter()
                .all(|arm| truth[arm.value.0.index()] == Some(true))
            {
                Some(true)
            } else if arms
                .iter()
                .all(|arm| truth[arm.value.0.index()] == Some(false))
            {
                Some(false)
            } else {
                None
            }
        }
        Form::Binder(Binder::Value {
            quant: Binding::Every,
            body: inner,
            ..
        }) => (truth[inner.0.index()] == Some(true)).then_some(true),
        _ => None,
    }
}

/// Evaluates whether `term` as a whole is a syntactic tautology (`Some(true)`),
/// contradiction (`Some(false)`), or neither (`None`).
pub(crate) fn root_truth(term: TermRef<'_>) -> Option<bool> {
    let body = term.body();
    let order = post_order(body, term.id);
    let mut table = CanonTable::new();
    let canon = table.intern_subgraph(body, 0, &order);
    let truth = compute_truth_table(body, &order, &canon);
    truth[term.id.0.index()]
}

/// Whether `term` is a trivially constant boolean guard/condition (syntactic
/// tautology/contradiction OR constant-folded boolean like `1 < 2` or `0 ≠ 1`).
pub(crate) fn is_constant_guard(term: TermRef<'_>) -> bool {
    let body = term.body();
    let order = post_order(body, term.id);
    let mut table = CanonTable::new();
    let canon = table.intern_subgraph(body, 0, &order);
    let truth = compute_truth_table(body, &order, &canon);
    if truth[term.id.0.index()].is_some() {
        return true;
    }
    let vals = fold_constants(body, &order);
    matches!(vals[term.id.0.index()], Some(ConstVal::Bool(_)))
}

/// Whether any subterm of `term` is a tautological or contradictory boolean
/// subexpression (`a ∨ ¬a`, `a ∨ b ∨ ¬a`, `x = x`, `x ≠ x`, `a ⇔ ¬a`, `¬true`,
/// `false ∨ false`, `true ⇒ false`, `x < x`, `x ≤ x`, `s ⊆ s`, `a ∧ ¬a`),
/// or a trivially constant branch/filter condition.
pub(crate) fn has_tautological_subexpr(term: TermRef<'_>) -> bool {
    let body = term.body();
    let order = post_order(body, term.id);
    let mut table = CanonTable::new();
    let canon = table.intern_subgraph(body, 0, &order);
    let truth = compute_truth_table(body, &order, &canon);
    let vals = fold_constants(body, &order);

    let is_const_cond = |id: TermId| {
        truth[id.0.index()].is_some() || matches!(vals[id.0.index()], Some(ConstVal::Bool(_)))
    };

    for &tid in &order {
        match &body.arena.get(tid.0).kind {
            Form::Op(
                Operation::Not { .. }
                | Operation::Equal(..)
                | Operation::Logic(..)
                | Operation::Order(..)
                | Operation::Subset(..),
            ) if truth[tid.0.index()].is_some() => {
                return true;
            }
            Form::Match(subjects, arms) => {
                if !subjects.is_empty() && subjects.iter().all(|s| vals[s.0.index()].is_some()) {
                    return true;
                }
                if arms.iter().any(|arm| arm.when.is_some_and(is_const_cond)) {
                    return true;
                }
            }
            Form::Binder(
                Binder::Value {
                    filter: Some(f), ..
                }
                | Binder::ByKeys {
                    filter: Some(f), ..
                },
            ) if is_const_cond(*f) => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Iterative check for whether `root` references any local in `targets`.
fn references_any_local(body: &Terms, root: TermId, targets: &[LocalId]) -> bool {
    if targets.is_empty() {
        return false;
    }
    let mut stack = vec![root];
    let mut visited = vec![false; body.arena.next()];
    let mut scratch = Vec::new();
    while let Some(tid) = stack.pop() {
        if visited[tid.0.index()] {
            continue;
        }
        visited[tid.0.index()] = true;
        if let Form::Local(id) = &body.arena.get(tid.0).kind
            && targets.contains(id)
        {
            return true;
        }
        scratch.clear();
        direct_children(body, tid, &mut scratch);
        stack.extend(scratch.iter().copied());
    }
    false
}

/// Iteratively scans `term` and returns `(has_pure_fn_call, has_domain_or_var)` for
/// literal-only rule detection (defeating unused-quantifier and ground set/member bypasses).
pub(crate) fn literal_rule_parts(term: TermRef<'_>) -> (bool, bool) {
    let body = term.body();
    let mut has_call = false;
    let mut has_domain_or_var = false;
    let mut stack = vec![term.id];
    let mut visited = vec![false; body.arena.next()];
    let mut scratch = Vec::new();
    let vals = fold_constants(body, &post_order(body, term.id));

    while let Some(tid) = stack.pop() {
        // A variant's name is the design's own text, as any other name is.
        has_domain_or_var |= body.term(tid).is_variants_name();
        if has_domain_or_var {
            break;
        }
        let (_, t) = peel_id(body, tid);
        if visited[t.0.index()] {
            continue;
        }
        visited[t.0.index()] = true;
        match &body.arena.get(t.0).kind {
            Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Gave(_)
            | Form::Atom(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Known(
                Written::Name(_) | Written::Member(_) | Written::Type(_) | Written::Check(_),
            )
            | Form::Op(
                Operation::Make {
                    of: Constructed::Record(_),
                    ..
                }
                | Operation::Field(..)
                | Operation::ArmField(..),
            ) => {
                has_domain_or_var = true;
            }
            Form::Call(callee, _, args) => {
                if !matches!(callee, Callee::Fn(_)) || args.is_empty() {
                    has_domain_or_var = true;
                } else {
                    has_call = true;
                    stack.extend(args.iter().copied());
                }
            }
            Form::Binder(Binder::Value {
                vars,
                over,
                body: inner,
                ..
            }) => {
                if let Domain::Collection(c) = over
                    && vals[c.0.index()].is_none()
                {
                    stack.push(*c);
                }
                if references_any_local(body, *inner, vars) {
                    has_domain_or_var = true;
                } else {
                    stack.push(*inner);
                }
            }
            Form::Binder(Binder::ByKeys {
                vars, over, keys, ..
            }) => {
                if let Domain::Collection(c) = over
                    && vals[c.0.index()].is_none()
                {
                    stack.push(*c);
                }
                if keys
                    .iter()
                    .any(|(k, _)| references_any_local(body, *k, vars))
                {
                    has_domain_or_var = true;
                } else {
                    stack.extend(keys.iter().map(|(k, _)| *k));
                }
            }
            _ => {
                scratch.clear();
                direct_children(body, t, &mut scratch);
                stack.extend(scratch.iter().copied());
            }
        }
    }
    (has_call, has_domain_or_var)
}
