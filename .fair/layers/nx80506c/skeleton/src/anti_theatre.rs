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
        todo!()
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
        todo!()
    }

    fn local(&self, local: LocalId) -> LocalId {
        todo!()
    }

    fn intern_term(&mut self, key: CanonTerm) -> u32 {
        todo!()
    }

    fn intern_pat(&mut self, key: CanonPat) -> u32 {
        todo!()
    }

    fn canon_pat_iterative(
        &mut self,
        body: &Terms,
        root_pat: PatId,
        term_ids: &[Option<u32>],
        pat_cache: &mut [Option<u32>],
    ) -> u32 {
        todo!()
    }

    fn intern_subgraph(
        &mut self,
        body: &Terms,
        body_tag: usize,
        order: &[TermId],
    ) -> Vec<Option<u32>> {
        todo!()
    }

    fn canon_one(
        &mut self,
        body: &Terms,
        body_tag: usize,
        tid: TermId,
        ids: &[Option<u32>],
        pat_cache: &mut [Option<u32>],
    ) -> u32 {
        todo!()
    }

    fn canon_op(
        &mut self,
        op: &Operation<Kept>,
        body_tag: usize,
        tid: TermId,
        ids: &[Option<u32>],
    ) -> u32 {
        todo!()
    }
}

/// Collects direct child `TermId`s of `tid`, including any `Test::Value` terms inside patterns.
fn direct_children(body: &Terms, tid: TermId, out: &mut Vec<TermId>) {
    todo!()
}

/// Iterative post-order traversal of every `TermId` reachable from `root`.
fn post_order(body: &Terms, root: TermId) -> Vec<TermId> {
    todo!()
}

/// Iterative structural equality using bottom-up canonical interning (handles
/// commutative binary ops in `O(N)` with zero call-stack recursion).
pub(crate) fn structurally_eq(a: TermRef<'_>, b: TermRef<'_>) -> bool {
    todo!()
}

/// Whether `a` and `b` are structurally identical where `b` reads `from` as `a` reads `to`.
pub(crate) fn structurally_eq_renaming(
    a: TermRef<'_>,
    b: TermRef<'_>,
    from: LocalId,
    to: LocalId,
) -> bool {
    todo!()
}

/// Peels `Narrowed` and `Coerce` iteratively.
fn peel_id(body: &Terms, mut id: TermId) -> (&Terms, TermId) {
    todo!()
}

/// Strips `Narrowed`, `Coerce`, and `Not` iteratively, returning `(inner_id, parity)`.
fn strip_not(body: &Terms, mut id: TermId) -> (TermId, bool) {
    todo!()
}

/// Whether `arm` is an unconditional wildcard/binding arm (no guard, only `_` or `@x` pats).
fn is_unconditional_wild_arm(body: &Terms, arm: &crate::forms::Arm<Kept>) -> bool {
    todo!()
}

/// Folds constant literal values bottom-up over `order`.
fn fold_constants(body: &Terms, order: &[TermId]) -> Vec<Option<ConstVal>> {
    todo!()
}

fn fold_arith(op: Arith, a: &ConstVal, b: &ConstVal) -> Option<ConstVal> {
    todo!()
}

fn fold_make(
    of: Constructed,
    fields: &[(FieldId, FieldSource<Kept>)],
    vals: &[Option<ConstVal>],
) -> Option<ConstVal> {
    todo!()
}

fn fold_op(op: &Operation<Kept>, vals: &[Option<ConstVal>]) -> Option<ConstVal> {
    todo!()
}

fn fold_one(body: &Terms, tid: TermId, vals: &[Option<ConstVal>]) -> Option<ConstVal> {
    todo!()
}

/// Checks whether a `Match` term has all arms returning the exact same folded constant value.
fn match_is_constant_output(
    body: &Terms,
    arms: &[crate::forms::Arm<Kept>],
    vals: &[Option<ConstVal>],
) -> bool {
    todo!()
}

/// Whether `root` or any subexpression under `root` is a constant-output `match`
/// (2+ arms or unconditional wildcard arm where every arm folds to the exact same constant).
pub(crate) fn has_constant_output_match(term: TermRef<'_>) -> bool {
    todo!()
}

/// Iterative check for complementary literals `(p, ¬p)` in a flattened disjunction
/// (`Or` / `Implies` / De Morgan `¬And`) using canonical `u32` term IDs (`O(k log k)`).
fn has_complementary_disjuncts(body: &Terms, root: TermId, canon: &[Option<u32>]) -> bool {
    todo!()
}

/// Iterative check for complementary literals `(p, ¬p)` in a flattened conjunction
/// (`And` / De Morgan `¬Or` / `¬Implies`) using canonical `u32` term IDs (`O(k log k)`).
fn has_complementary_conjuncts(body: &Terms, root: TermId, canon: &[Option<u32>]) -> bool {
    todo!()
}

/// Computes `truth[tid] = Some(true)` (tautology) / `Some(false)` (contradiction) / `None`
/// bottom-up in a single `O(N log N)` pass over `order` (flattening only maximal chains).
fn compute_truth_table(body: &Terms, order: &[TermId], canon: &[Option<u32>]) -> Vec<Option<bool>> {
    todo!()
}

fn eval_truth_one(
    body: &Terms,
    tid: TermId,
    canon: &[Option<u32>],
    truth: &[Option<bool>],
    in_disj_chain: &[bool],
    in_conj_chain: &[bool],
) -> Option<bool> {
    todo!()
}

/// Evaluates whether `term` as a whole is a syntactic tautology (`Some(true)`),
/// contradiction (`Some(false)`), or neither (`None`).
pub(crate) fn root_truth(term: TermRef<'_>) -> Option<bool> {
    todo!()
}

/// Whether `term` is a trivially constant boolean guard/condition (syntactic
/// tautology/contradiction OR constant-folded boolean like `1 < 2` or `0 ≠ 1`).
pub(crate) fn is_constant_guard(term: TermRef<'_>) -> bool {
    todo!()
}

/// Whether any subterm of `term` is a tautological or contradictory boolean
/// subexpression (`a ∨ ¬a`, `a ∨ b ∨ ¬a`, `x = x`, `x ≠ x`, `a ⇔ ¬a`, `¬true`,
/// `false ∨ false`, `true ⇒ false`, `x < x`, `x ≤ x`, `s ⊆ s`, `a ∧ ¬a`),
/// or a trivially constant branch/filter condition.
pub(crate) fn has_tautological_subexpr(term: TermRef<'_>) -> bool {
    todo!()
}

/// Iterative check for whether `root` references any local in `targets`.
fn references_any_local(body: &Terms, root: TermId, targets: &[LocalId]) -> bool {
    todo!()
}

/// Iteratively scans `term` and returns `(has_pure_fn_call, has_domain_or_var)` for
/// literal-only rule detection (defeating unused-quantifier and ground set/member bypasses).
pub(crate) fn literal_rule_parts(term: TermRef<'_>) -> (bool, bool) {
    todo!()
}
