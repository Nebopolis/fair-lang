//! Deterministic concrete vector synthesis directly from `.fair` declarations.
//!
//! For every pure `pub const`, concrete pure `pub fn`, and concrete pure `pub` inherent `op`
//! on a `pub record` or `pub enum` in a [`Design`], synthesizes
//! boundary-covering concrete inputs (enumerating finite booleans/enums, extracting
//! integer and text boundary literals from the callable and folder constants, and
//! constructing refined records/options/lists/sets/maps), evaluates them in memory through
//! `fair-interp`, and emits a crisp deduplicated covering set of `.fair` expressions.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use fair_base::{FolderPath, Name, NodeKey, Plainly, Word};
use fair_lang_base::Rational;
use fair_names::layout::Layouts;
use fair_names::symbols::{
    Callable, EnumId, FieldId, FnId, Generic, Group as _, MethodId, Provider, RecordId, Sym,
    TypeParamId, VariantId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::value::{ModelNoValue, ModelValue};
use fair_syntax::{CollectionKind, Kw, NodeRef};
use fair_terms::{Form, Operation, TermRef};
use fair_types::kind::{Base, Chars, TyForm, TyId};
use fair_types::num::NumBase;
use fair_value::{Bound, EvalValue, Literal, NoValue, ValueOf};

use crate::eval::Eval;
use crate::interp::interpreted::Interpreted;

const MAX_TRIALS_PER_FN: usize = 128;
const MAX_VECTORS_PER_FN: usize = 8;
const MAX_DISTINCT_OUTPUT_VECTORS: usize = 8;
const MAX_PER_OUTPUT: usize = 2;
const MAX_INT_CANDIDATES: usize = 8;
const MAX_TEXT_CANDIDATES: usize = 8;
const MAX_SYNTH_DEPTH: usize = 12;
const DEEP_BRANCH_CUTOFF: usize = 4;
const MAX_OPAQUE_ROUNDS: usize = 2;
const MAX_OPAQUE_PER_RECORD: usize = 4;
const MAX_OPAQUE_TRIALS_PER_CTOR: usize = 24;

/// One concrete call the design can build, of an exported op or `pub const`, as `.fair` text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CandidateCall {
    /// Deterministic content-addressed identifier (e.g. `language.ties.is_ties_header#a1b2c3d4`),
    /// the same while `node` and `expr` are.
    pub id: String,
    /// Fully qualified `.fair` node path.
    pub node: String,
    /// Stable `NodeKey` of the declaring `.fair` node, if keyed.
    pub key: Option<NodeKey>,
    /// The folder in which `expr` evaluates.
    pub folder: FolderPath,
    /// Required `use <folder> { <Type> }` imports for argument types from sibling folders.
    pub uses: Vec<String>,
    /// Concrete `.fair` call or constant expression.
    pub expr: String,
}

/// A case's id: `node`, then a hash of its `.fair` text.
fn case_id(node: &str, text: &str) -> String {
    todo!()
}

impl CandidateCall {
    fn new(
        node: String,
        key: Option<NodeKey>,
        folder: FolderPath,
        uses: Vec<String>,
        expr: String,
    ) -> Self {
        todo!()
    }
}

/// One deterministically synthesized concrete `.fair` input/output verification vector.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SynthesizedVector {
    /// The call.
    pub call: CandidateCall,
    /// Canonical printed value produced by `fair-interp`.
    pub expected: String,
}

#[derive(Default)]
struct FolderSeeds {
    priority_ints: Vec<i64>,
    priority_durations: Vec<i64>,
    priority_texts: Vec<String>,
    ints: BTreeSet<i64>,
    durations: BTreeSet<i64>,
    texts: BTreeSet<String>,
}

impl FolderSeeds {
    fn push_priority_int(&mut self, v: i64) {
        todo!()
    }

    fn push_priority_duration(&mut self, v: i64) {
        todo!()
    }

    fn push_priority_text(&mut self, s: String) {
        todo!()
    }
}

type UseSet = BTreeSet<(FolderPath, String)>;

#[derive(Default)]
struct OpaquePool {
    by_record: BTreeMap<RecordId, Vec<EvalValue>>,
    exprs: BTreeMap<(RecordId, EvalValue), (String, UseSet)>,
}

struct DiscoveredOpaque {
    rec_id: RecordId,
    richness: usize,
    val: EvalValue,
    expr: String,
    uses: UseSet,
}

struct RankedOpaque {
    richness: usize,
    expr: String,
    val: EvalValue,
    uses: UseSet,
}

impl OpaquePool {
    fn insert(
        &mut self,
        rec_id: RecordId,
        val: EvalValue,
        expr: String,
        uses: BTreeSet<(FolderPath, String)>,
    ) {
        todo!()
    }
}

/// Where and for what a case writes its values, which decides which it builds from their fields.
#[derive(Clone, Copy)]
struct WrittenIn<'p> {
    /// The values of exported opaque records the exported ops that return them build, each
    /// written as its call.
    pool: &'p OpaquePool,
    /// The folder the case is written in; none for a pool constructor's arguments, written in
    /// whichever folder takes the value.
    folder: Option<&'p FolderPath>,
}

/// Whether a value of the enum declared at `enum_sym` is built and written as a literal: where it
/// is exported, since a vector writes only what an adapter builds through the public surface.
fn builds_enum(model: &Modelled, enum_sym: Sym) -> bool {
    todo!()
}

struct SynthCtx<'m, 'p> {
    model: &'m Modelled,
    eval: Eval<'m>,
    written: WrittenIn<'p>,
    active_records: Vec<RecordId>,
    active_enums: Vec<EnumId>,
}

impl<'m, 'p> SynthCtx<'m, 'p> {
    fn new(delivered: &'m Interpreted, written: WrittenIn<'p>) -> Self {
        todo!()
    }
}

/// An exported `fn` or inherent `op`.
#[derive(Clone, Copy)]
enum Op {
    Fn(FnId),
    Method(MethodId),
}

/// What the generator calls an op for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// A candidate call or vector of the op itself.
    Call,
    /// A pool constructor of the exported opaque record it returns.
    Constructor,
}

/// An op the generator builds cases of, with what a case of it needs.
struct Admitted {
    at: NodeRef,
    key: Option<NodeKey>,
    node_path: String,
    folder: FolderPath,
    params: Vec<(Name, TyId)>,
    call: OpCall,
}

/// How a call of an exported `fn` or inherent `op` is made and written.
struct OpCall {
    callable: Callable,
    /// What a call is written with: the `fn`'s name, or `Owner.op`.
    head: String,
    /// The name a call's use line imports: the `fn`'s or the owner's.
    imported: String,
    /// Whether it is an inherent `op`, written with its parentheses even with no argument.
    method: bool,
    result: Option<TyId>,
    /// Whether it is a method that writes its receiver, which the interpreter does not call.
    writes: bool,
}

impl Admitted {
    fn param_tys(&self) -> Vec<TyId> {
        todo!()
    }
}

impl OpCall {
    fn render(&self, args: &[String]) -> String {
        todo!()
    }
}

/// A trial that evaluated, with its printed result and that result's richness.
#[derive(Clone, Copy)]
struct CandidateVector<'t> {
    trial: &'t Trial,
    expected: &'t str,
    output_richness: usize,
}

/// One argument tuple of an op within the generator's bounds whose arguments print, with the
/// interpreter's clean printed result and its richness where it evaluates to one.
struct Trial {
    /// The call as `.fair` text.
    expr: String,
    uses: Vec<String>,
    arg_richness: usize,
    evaluated: Option<(String, usize)>,
}

impl Trial {
    fn vector(&self) -> Option<CandidateVector<'_>> {
        todo!()
    }
}

/// Every trial of one op.
struct OpTrials {
    node_path: String,
    key: Option<NodeKey>,
    folder: FolderPath,
    trials: Vec<Trial>,
}

impl OpTrials {
    fn call(&self, expr: String, uses: Vec<String>) -> CandidateCall {
        todo!()
    }
}

/// Design-level identity and source lookup hooks supplied by `fair-lang` during vector synthesis.
pub trait VectorHooks {
    /// Returns the stable `NodeKey` for a syntax node reference, if keyed.
    fn keyed(&self, at: NodeRef) -> Option<NodeKey>;
    /// Whether `key` is a trivial constant-returning function skipped by vector synthesis.
    fn is_trivial_const_fn(&self, key: NodeKey) -> bool;
    /// Returns the raw `.fair` source slice for `key`, if available.
    fn whole_source(&self, key: NodeKey) -> Option<&str>;
    /// Returns the `NodeKey`s directly read by `key` or any node under `key`.
    fn reads_under(&self, key: NodeKey) -> Vec<NodeKey>;
    /// The expression at `at` as the design writes it, where a design file holds it.
    fn expression(&self, at: NodeRef) -> Option<String>;
}

/// Deterministically synthesizes concrete verification vectors for every pure `pub const`,
/// parameterized pure `pub fn`, and pure `pub` inherent `op` on a `pub record` or `pub enum`
/// declared in `delivered`.
#[must_use]
pub fn synthesize_vectors(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
) -> Vec<SynthesizedVector> {
    todo!()
}

/// Every exported inherent `op`, then every exported `fn`, of the design.
fn exported_ops(model: &Modelled) -> Vec<Op> {
    todo!()
}

/// Every inherent `op`, then every `fn`, of the design, exported or not.
fn design_ops(model: &Modelled) -> Vec<Op> {
    todo!()
}

/// What a case of an op needs that differs between a `fn` and an inherent `op`.
struct Shape {
    folder: FolderPath,
    generic: bool,
    call: OpCall,
}

/// The [`Shape`] of `op`; none where the generator calls it for no `purpose`.
fn shape(model: &Modelled, op: Op, purpose: Purpose) -> Option<Shape> {
    todo!()
}

/// What a case of `op` for `purpose` needs; none for an op outside the code, which states nothing
/// of the code, and for one the generator builds no case of.
fn admit(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    op: Op,
    purpose: Purpose,
) -> Option<Admitted> {
    todo!()
}

fn has_restrict_attr(decl: Declared<'_, Any>) -> bool {
    todo!()
}

fn exported_opaque_return(model: &Modelled, return_ty: TyId) -> Option<RecordId> {
    todo!()
}

fn seed_opaque_consts(delivered: &Interpreted, pool: &mut OpaquePool) {
    todo!()
}

fn format_opaque_call_args(
    model: &Modelled,
    args: &[EvalValue],
    param_domains: &[(TyId, Vec<EvalValue>)],
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<Vec<String>> {
    todo!()
}

/// Each value of an exported opaque record that an exported op returning it builds from the
/// pool as it stands, within the bounds.
fn discover_opaques(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    folder_seeds: &BTreeMap<FolderPath, FolderSeeds>,
    const_seeds_by_key: &BTreeMap<NodeKey, (EvalValue, bool)>,
    pool: &OpaquePool,
    discovered: &mut Vec<DiscoveredOpaque>,
) {
    todo!()
}

fn insert_discovered_opaques(pool: &mut OpaquePool, discovered: Vec<DiscoveredOpaque>) {
    todo!()
}

fn build_opaque_pool(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    folder_seeds: &BTreeMap<FolderPath, FolderSeeds>,
    const_seeds_by_key: &BTreeMap<NodeKey, (EvalValue, bool)>,
) -> OpaquePool {
    todo!()
}

fn collect_const_seeds(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    out: &mut Vec<SynthesizedVector>,
) -> (
    BTreeMap<FolderPath, FolderSeeds>,
    BTreeMap<NodeKey, (EvalValue, bool)>,
) {
    todo!()
}

fn is_outside_code(model: &Modelled, decl: Declared<'_, Any>) -> bool {
    todo!()
}

fn is_undecided_root(mut term: TermRef<'_>) -> bool {
    todo!()
}

fn build_fn_seeds(
    key: Option<NodeKey>,
    folder: &FolderPath,
    hooks: &impl VectorHooks,
    folder_seeds: &BTreeMap<FolderPath, FolderSeeds>,
    const_seeds_by_key: &BTreeMap<NodeKey, (EvalValue, bool)>,
) -> FolderSeeds {
    todo!()
}

/// Each parameter type with its values.
type Domains = Vec<(TyId, Vec<EvalValue>)>;

/// The values of each parameter type, or the index of the first with none and why.
fn synth_param_domains(
    ctx: &mut SynthCtx<'_, '_>,
    param_tys: &[TyId],
    seeds: &FolderSeeds,
) -> Result<Domains, (usize, Unmade)> {
    todo!()
}

/// The trials of `op`: each argument tuple within the bounds whose arguments print, with the
/// interpreter's result where it computes one; none where there is none. A call the interpreter
/// stops at its depth bound is left out.
fn synthesize_trials(
    delivered: &Interpreted,
    written: WrittenIn<'_>,
    op: &Admitted,
    seeds: &FolderSeeds,
) -> Option<OpTrials> {
    todo!()
}

/// Whether the evaluation stopped at the interpreter's call depth bound.
fn past_depth(why: &NoValue) -> bool {
    todo!()
}

/// The value the design fixes of a `const`, as the interpreter computes it, in the form a reader
/// of code states a constant in. `Display` writes it as the design says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedValue {
    /// Its form.
    pub form: ValueForm,
    said: String,
}

/// The form of a value the design fixes, by the forms a reader of code states a constant in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueForm {
    /// A whole number of type `int`.
    Int(i128),
    /// A number of type `ratio`.
    Ratio(DesignRatio),
    /// A duration, in whole milliseconds.
    Millis(i128),
    /// A truth value.
    Bool(bool),
    /// A text or a path.
    Text(String),
    /// A list of texts, in order.
    Texts(Vec<String>),
    /// A set of texts.
    TextSet(BTreeSet<String>),
    /// A value of a form no reader of code states, such as a record, a variant or an optional.
    Other,
    /// The design computes no value of it.
    Unvalued,
}

/// A `ratio` the design fixes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesignRatio(Rational);

impl DesignRatio {
    /// Whether the number `written` is this ratio.
    #[must_use]
    pub fn is(self, written: fair_base::Decimal) -> bool {
        todo!()
    }
}

impl fmt::Display for FixedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The whole milliseconds of each duration `value` holds, where its type `ty` is a duration or an
/// optional, a list or a set of them; none for a value of any other type.
#[must_use]
pub fn stated_millis(model: &Modelled, value: &ModelValue<'_>, ty: TyId) -> Option<Vec<i128>> {
    todo!()
}

/// Whether each number a value of the type `ty` holds is a duration.
fn holds_durations(model: &Modelled, ty: TyId) -> bool {
    todo!()
}

/// `value`, what the interpreter computes of the body of a `const` of the type `ty` in `model`, in
/// the form a reader of code states a constant in.
#[must_use]
pub fn fixed_value(
    model: &Modelled,
    value: &Result<ModelValue<'_>, ModelNoValue<'_>>,
    ty: TyId,
) -> FixedValue {
    todo!()
}

/// The generator built no value of a type within its bounds.
struct Unmade;

/// The values the generator builds of a type, never none, or why it builds none.
type Made = Result<Vec<EvalValue>, Unmade>;

/// The type of `field` read of a value of `holder`, at the holder's type arguments.
fn field_ty(model: &Modelled, holder: TyId, field: FieldId) -> Option<TyId> {
    todo!()
}

impl SynthCtx<'_, '_> {
    /// Whether `val` meets `ask`.
    fn meets_ask(&mut self, ask: &fair_types::asks::Ask, val: &EvalValue) -> bool {
        todo!()
    }

    fn filter_by_asks(
        &mut self,
        raw: &[EvalValue],
        asks: &[fair_types::asks::Ask],
    ) -> Vec<EvalValue> {
        todo!()
    }

    fn synth_values(&mut self, ty_id: TyId, seeds: &FolderSeeds, depth: usize) -> Made {
        todo!()
    }

    fn synth_listed(
        &mut self,
        kind: CollectionKind,
        of: TyId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Vec<EvalValue> {
        todo!()
    }

    fn synth_map(
        &mut self,
        key_ty: TyId,
        val_ty: TyId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Vec<EvalValue> {
        todo!()
    }

    fn synth_unrefined(&mut self, ty_id: TyId, seeds: &FolderSeeds, depth: usize) -> Made {
        todo!()
    }

    fn synth_sum(&mut self, arms: &[TyId], seeds: &FolderSeeds, depth: usize) -> Made {
        todo!()
    }

    fn synth_enum(
        &mut self,
        enum_ty: TyId,
        enum_id: EnumId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        todo!()
    }

    fn synth_variant_payloads(
        &mut self,
        enum_ty: TyId,
        variant: VariantId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        todo!()
    }

    /// The values of `field` of a value of `holder`, a record or enum type, at `depth`; or why it
    /// has none, the field named.
    fn synth_field(
        &mut self,
        holder: TyId,
        field: FieldId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        todo!()
    }

    fn synth_tuple(&mut self, elem_tys: &[TyId], seeds: &FolderSeeds, depth: usize) -> Made {
        todo!()
    }

    /// The pool's values of `rec_id`, an exported opaque record; none for any other record.
    fn pooled(&self, rec_id: RecordId) -> Vec<EvalValue> {
        todo!()
    }

    /// Whether the values of `rec_id` are the pool's alone: the case does not write it as a
    /// literal, or it is being built already, so it holds itself.
    fn pooled_only(&self, rec_id: RecordId) -> bool {
        todo!()
    }

    fn synth_record(
        &mut self,
        rec_ty: TyId,
        rec_id: RecordId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        todo!()
    }

    fn synth_record_inner(
        &mut self,
        rec_ty: TyId,
        rec_id: RecordId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        todo!()
    }

    /// Bounded Cartesian fallback for refined records whose cross-field `where` invariant rejects
    /// single-field variations of `base` (for example `RepoDir { steps, depth }` where
    /// `steps = none ⇔ depth = 0`).
    fn synth_record_satisfying(
        &mut self,
        rec_ty: TyId,
        rec_id: RecordId,
        seeds: &FolderSeeds,
        depth: usize,
        asks: &[fair_types::asks::Ask],
        want: usize,
    ) -> Vec<EvalValue> {
        todo!()
    }

    fn synth_record_satisfying_inner(
        &mut self,
        rec_ty: TyId,
        rec_id: RecordId,
        seeds: &FolderSeeds,
        depth: usize,
        asks: &[fair_types::asks::Ask],
        want: usize,
    ) -> Vec<EvalValue> {
        todo!()
    }
}

fn build_int_candidates(priority_ints: &[i64], seed_ints: &BTreeSet<i64>) -> Vec<EvalValue> {
    todo!()
}

fn build_duration_candidates(
    priority_durations: &[i64],
    seed_durations: &BTreeSet<i64>,
) -> Vec<EvalValue> {
    todo!()
}

fn build_text_candidates(
    priority_texts: &[String],
    seed_texts: &BTreeSet<String>,
) -> Vec<EvalValue> {
    todo!()
}

fn build_arg_tuples(domains: &[(TyId, Vec<EvalValue>)]) -> Vec<Vec<EvalValue>> {
    todo!()
}

fn dedup_values(vals: Vec<EvalValue>) -> Vec<EvalValue> {
    todo!()
}

fn value_richness(model: &Modelled, val: &EvalValue) -> usize {
    todo!()
}

fn select_covering_vectors(evaluated: Vec<CandidateVector<'_>>) -> Vec<CandidateVector<'_>> {
    todo!()
}

fn collect_value_seeds(
    val: &EvalValue,
    is_duration: bool,
    priority: bool,
    seeds: &mut FolderSeeds,
) {
    todo!()
}

fn extract_source_seeds(src: &str, seeds: &mut FolderSeeds) {
    todo!()
}

fn is_exported_opaque_record(model: &Modelled, rec_id: RecordId) -> bool {
    todo!()
}

fn is_opaque_or_private_record(model: &Modelled, rec_id: RecordId) -> bool {
    todo!()
}

fn contains_opaque_or_private_type(model: &Modelled, val: &EvalValue) -> bool {
    todo!()
}

fn is_clean_output(model: &Modelled, expected: &str, val: &EvalValue) -> bool {
    todo!()
}

fn folder_of_sym(model: &Modelled, sym: Sym) -> FolderPath {
    todo!()
}

fn escape_ident(name: &str) -> String {
    todo!()
}

fn escape_fair_text(s: &str) -> Option<String> {
    todo!()
}

fn record_use_if_needed(
    def_folder: FolderPath,
    name: &str,
    fn_folder: Option<&FolderPath>,
    uses: &mut BTreeSet<(FolderPath, String)>,
) {
    todo!()
}

/// `val`, a value of `ty_id`, as `.fair` text written as `written` says, with the use line of each
/// name it takes from another folder; none for a value it cannot write.
fn format_eval_arg(
    model: &Modelled,
    val: &EvalValue,
    ty_id: TyId,
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<String> {
    todo!()
}

/// `val`, a value of the record type `holder`, as `.fair` text: the pool's call that builds it, or
/// else a literal where `written` builds the record from its fields.
fn format_eval_record(
    model: &Modelled,
    val: &EvalValue,
    holder: TyId,
    fv: &fair_value::FieldValues<RecordId, EvalValue>,
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<String> {
    todo!()
}

fn format_eval_collection<'a>(
    model: &Modelled,
    kind: CollectionKind,
    items: impl ExactSizeIterator<Item = &'a EvalValue>,
    ty_id: TyId,
    unrefined: &TyForm,
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<String> {
    todo!()
}

fn format_eval_map(
    model: &Modelled,
    pairs: &BTreeMap<EvalValue, EvalValue>,
    ty_id: TyId,
    unrefined: &TyForm,
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<String> {
    todo!()
}

fn variant_fields(layouts: &Layouts, variant: VariantId) -> Option<Vec<FieldId>> {
    todo!()
}

/// The value `fv` of the record or variant written `head`, of the type `holder`, as `.fair` text.
fn format_fields<K: Copy>(
    model: &Modelled,
    (head, holder): (&str, TyId),
    fv: &fair_value::FieldValues<K, EvalValue>,
    fields: Vec<FieldId>,
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<String> {
    todo!()
}

fn format_use_lines(uses: &BTreeSet<(FolderPath, String)>) -> Vec<String> {
    todo!()
}
