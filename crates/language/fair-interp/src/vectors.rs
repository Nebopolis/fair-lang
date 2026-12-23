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
    format!("{node}#{}", fair_base::ShortHash::of(text.as_bytes()))
}

impl CandidateCall {
    fn new(
        node: String,
        key: Option<NodeKey>,
        folder: FolderPath,
        uses: Vec<String>,
        expr: String,
    ) -> Self {
        Self {
            id: case_id(&node, &expr),
            node,
            key,
            folder,
            uses,
            expr,
        }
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
        if !self.priority_ints.contains(&v) {
            self.priority_ints.push(v);
        }
        self.ints.insert(v);
    }

    fn push_priority_duration(&mut self, v: i64) {
        if !self.priority_durations.contains(&v) {
            self.priority_durations.push(v);
        }
        self.durations.insert(v);
    }

    fn push_priority_text(&mut self, s: String) {
        if !self.priority_texts.contains(&s) {
            self.priority_texts.push(s.clone());
        }
        self.texts.insert(s);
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
        let key = (rec_id, val.clone());
        if self.exprs.contains_key(&key) {
            return;
        }
        let slot = self.by_record.entry(rec_id).or_default();
        if slot.len() >= MAX_OPAQUE_PER_RECORD {
            return;
        }
        slot.push(val);
        self.exprs.insert(key, (expr, uses));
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
    model.signed().names().symbols().get(enum_sym).exported()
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
        Self {
            model: delivered.model(),
            eval: Eval::over(delivered),
            written,
            active_records: Vec::new(),
            active_enums: Vec::new(),
        }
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
        self.params.iter().map(|(_, ty)| *ty).collect()
    }
}

impl OpCall {
    fn render(&self, args: &[String]) -> String {
        if !self.method && args.is_empty() {
            self.head.clone()
        } else {
            format!("{}({})", self.head, args.join(", "))
        }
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
        let (expected, output_richness) = self.evaluated.as_ref()?;
        Some(CandidateVector {
            trial: self,
            expected,
            output_richness: *output_richness,
        })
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
        CandidateCall::new(
            self.node_path.clone(),
            self.key,
            self.folder.clone(),
            uses,
            expr,
        )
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
    let mut out = Vec::new();
    let (folder_seeds, const_seeds_by_key) = collect_const_seeds(delivered, hooks, &mut out);
    let pool = build_opaque_pool(delivered, hooks, &folder_seeds, &const_seeds_by_key);
    for op in design_ops(delivered.model()) {
        let Some(admitted) = admit(delivered, hooks, op, Purpose::Call) else {
            continue;
        };
        if admitted.call.writes {
            continue;
        }
        let seeds = build_fn_seeds(
            admitted.key,
            &admitted.folder,
            hooks,
            &folder_seeds,
            &const_seeds_by_key,
        );
        let written = WrittenIn {
            pool: &pool,
            folder: Some(&admitted.folder),
        };
        let Some(op) = synthesize_trials(delivered, written, &admitted, &seeds) else {
            continue;
        };
        let evaluated = op.trials.iter().filter_map(Trial::vector).collect();
        for chosen in select_covering_vectors(evaluated) {
            out.push(SynthesizedVector {
                call: op.call(chosen.trial.expr.clone(), chosen.trial.uses.clone()),
                expected: chosen.expected.to_owned(),
            });
        }
    }
    out.sort();
    out
}

/// Every exported inherent `op`, then every exported `fn`, of the design.
fn exported_ops(model: &Modelled) -> Vec<Op> {
    let methods = (model.declared_by_design::<kind::Method>())
        .filter(Declared::exported)
        .map(|decl| Op::Method(decl.id()));
    let fns = (model.declared_by_design::<kind::Fn>())
        .filter(Declared::exported)
        .map(|decl| Op::Fn(decl.id()));
    methods.chain(fns).collect()
}

/// Every inherent `op`, then every `fn`, of the design, exported or not.
fn design_ops(model: &Modelled) -> Vec<Op> {
    let methods = (model.declared_by_design::<kind::Method>()).map(|decl| Op::Method(decl.id()));
    let fns = (model.declared_by_design::<kind::Fn>()).map(|decl| Op::Fn(decl.id()));
    methods.chain(fns).collect()
}

/// What a case of an op needs that differs between a `fn` and an inherent `op`.
struct Shape {
    folder: FolderPath,
    generic: bool,
    call: OpCall,
}

/// The [`Shape`] of `op`; none where the generator calls it for no `purpose`.
fn shape(model: &Modelled, op: Op, purpose: Purpose) -> Option<Shape> {
    let symbols = model.signed().names().symbols();
    let shape = match op {
        Op::Fn(f) => {
            let decl = model.handle::<kind::Fn>(f);
            if decl.is_unconstrained_free() {
                return None;
            }
            if decl.is_degenerate() {
                return None;
            }
            let name = decl.name().as_str();
            Shape {
                folder: folder_of_sym(model, f.symbol()),
                generic: !symbols.under::<TypeParamId>(f).is_empty(),
                call: OpCall {
                    callable: Callable::Fn(f),
                    head: escape_ident(name),
                    imported: name.to_owned(),
                    method: false,
                    result: None,
                    writes: false,
                },
            }
        }
        Op::Method(m) => {
            let decl = model.handle::<kind::Method>(m);
            let owner_sym = match symbols.owner(m) {
                Provider::Record(id) => id.symbol(),
                Provider::Enum(id) => id.symbol(),
                Provider::Alias(_) => return None,
            };
            if !symbols.get(owner_sym).exported() {
                return None;
            }
            if has_restrict_attr(model.declaration(owner_sym)) {
                return None;
            }
            if decl.is_unconstrained_free() {
                return None;
            }
            if decl.is_degenerate() {
                return None;
            }
            let writes = decl.is_framed() || decl.frames();
            if writes && (purpose == Purpose::Constructor || !decl.writes_only_receiver()) {
                return None;
            }
            let owner = symbols.get(owner_sym).name().as_str();
            Shape {
                folder: folder_of_sym(model, owner_sym),
                generic: !symbols.type_params_of(Generic::Method(m)).is_empty(),
                call: OpCall {
                    callable: Callable::Method(m),
                    head: format!(
                        "{}.{}",
                        escape_ident(owner),
                        escape_ident(decl.name().as_str())
                    ),
                    imported: owner.to_owned(),
                    method: true,
                    result: None,
                    writes,
                },
            }
        }
    };
    Some(shape)
}

/// What a case of `op` for `purpose` needs; none for an op outside the code, which states nothing
/// of the code, and for one the generator builds no case of.
fn admit(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    op: Op,
    purpose: Purpose,
) -> Option<Admitted> {
    let model = delivered.model();
    let symbols = model.signed().names().symbols();
    let (any, at) = match op {
        Op::Fn(f) => {
            let decl = model.handle::<kind::Fn>(f);
            (model.declaration(decl.sym()), decl.at()?)
        }
        Op::Method(m) => {
            let decl = model.handle::<kind::Method>(m);
            (model.declaration(decl.sym()), decl.at()?)
        }
    };
    if is_outside_code(model, any) {
        return None;
    }
    let key = hooks.keyed(at);
    if !any.exported() {
        return None;
    }
    let Shape {
        folder,
        generic,
        mut call,
    } = shape(model, op, purpose)?;
    if has_restrict_attr(any) {
        return None;
    }
    if purpose == Purpose::Call && key.is_some_and(|k| hooks.is_trivial_const_fn(k)) {
        return None;
    }
    if generic {
        return None;
    }
    if !call.writes {
        let Ok(Some(opened)) = model.bodies().open(call.callable) else {
            return None;
        };
        if is_undecided_root(opened.root()) || opened.root().has_hole() {
            return None;
        }
    }
    let sigs = model.signed().sigs();
    let signed = match op {
        Op::Fn(f) => sigs.of(f).ok().map(|sig| (&sig.params, sig.result)),
        Op::Method(m) => sigs.of(m).ok().map(|sig| (&sig.params, sig.result)),
    };
    let (param_ids, result) = signed?;
    call.result = result;
    let params = (param_ids.iter())
        .map(|&param| {
            let name = symbols.get(param.symbol()).name().clone();
            sigs.of(param).ok().map(|&ty| (name, ty))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Admitted {
        at,
        key,
        node_path: any.path().to_string(),
        folder,
        params,
        call,
    })
}

fn has_restrict_attr(decl: Declared<'_, Any>) -> bool {
    std::iter::successors(Some(decl), Declared::above).any(|ancestor| {
        ancestor.attrs().any(|attr| {
            let raw = attr.record().path().to_string();
            let norm = raw.strip_prefix("std.").unwrap_or(&raw);
            let norm = norm.strip_prefix("core.").unwrap_or(norm);
            norm == "restrict"
        })
    })
}

fn exported_opaque_return(model: &Modelled, return_ty: TyId) -> Option<RecordId> {
    let types = model.signed().types();
    let unref = types.ty(return_ty).unrefined().id();
    let TyForm::Record(r) = types.kind(unref) else {
        return None;
    };
    (r.args.is_empty() && is_exported_opaque_record(model, r.of)).then_some(r.of)
}

fn seed_opaque_consts(delivered: &Interpreted, pool: &mut OpaquePool) {
    let model = delivered.model();
    let mut const_eval = Eval::over(delivered);
    for decl in model.declared_by_design::<kind::Const>() {
        if !decl.exported()
            || is_outside_code(model, model.declaration(decl.sym()))
            || has_restrict_attr(model.declaration(decl.sym()))
        {
            continue;
        }
        if let Some(sound) = decl.sound()
            && let Ok(val) = const_eval.value(sound.root())
            && let ValueOf::Record(fv) = val.raw()
            && is_exported_opaque_record(model, fv.of())
        {
            let name = escape_ident(decl.name().as_str());
            let folder = folder_of_sym(model, decl.id().symbol());
            let mut uses = BTreeSet::new();
            if !folder.names().is_empty() {
                uses.insert((folder, decl.name().as_str().to_owned()));
            }
            pool.insert(fv.of(), val.raw().clone(), name, uses);
        }
    }
}

fn format_opaque_call_args(
    model: &Modelled,
    args: &[EvalValue],
    param_domains: &[(TyId, Vec<EvalValue>)],
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<Vec<String>> {
    let mut formatted = Vec::with_capacity(args.len());
    for (arg, (ty_id, _)) in args.iter().zip(param_domains) {
        formatted.push(format_eval_arg(model, arg, *ty_id, written, uses)?);
    }
    Some(formatted)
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
    let model = delivered.model();
    for op in exported_ops(model) {
        let Some(ctor) = admit(delivered, hooks, op, Purpose::Constructor) else {
            continue;
        };
        let call = &ctor.call;
        let Some(target_rec) = call.result.and_then(|ty| exported_opaque_return(model, ty)) else {
            continue;
        };
        if pool
            .by_record
            .get(&target_rec)
            .is_some_and(|v| v.len() >= MAX_OPAQUE_PER_RECORD)
        {
            continue;
        }
        let seeds = build_fn_seeds(
            ctor.key,
            &ctor.folder,
            hooks,
            folder_seeds,
            const_seeds_by_key,
        );
        let written = WrittenIn { pool, folder: None };
        let mut ctx = SynthCtx::new(delivered, written);
        let Ok(param_domains) = synth_param_domains(&mut ctx, &ctor.param_tys(), &seeds) else {
            continue;
        };
        for args in build_arg_tuples(&param_domains)
            .into_iter()
            .take(MAX_OPAQUE_TRIALS_PER_CTOR)
        {
            let Ok(val) = ctx.eval.call_callable(call.callable, &args, ctor.at) else {
                continue;
            };
            if !matches!(val.raw(), ValueOf::Record(fv) if fv.of() == target_rec) {
                continue;
            }
            let mut uses = BTreeSet::new();
            if !ctor.folder.names().is_empty() {
                uses.insert((ctor.folder.clone(), call.imported.clone()));
            }
            let Some(formatted) =
                format_opaque_call_args(model, &args, &param_domains, written, &mut uses)
            else {
                continue;
            };
            discovered.push(DiscoveredOpaque {
                rec_id: target_rec,
                richness: value_richness(model, val.raw()),
                val: val.raw().clone(),
                expr: call.render(&formatted),
                uses,
            });
        }
    }
}

fn insert_discovered_opaques(pool: &mut OpaquePool, discovered: Vec<DiscoveredOpaque>) {
    let mut by_rec: BTreeMap<RecordId, BTreeMap<EvalValue, RankedOpaque>> = BTreeMap::new();
    for item in discovered {
        let entry = by_rec.entry(item.rec_id).or_default();
        entry
            .entry(item.val.clone())
            .and_modify(|cur| {
                if item.expr.len() < cur.expr.len()
                    || (item.expr.len() == cur.expr.len() && item.expr < cur.expr)
                {
                    *cur = RankedOpaque {
                        richness: item.richness,
                        expr: item.expr.clone(),
                        val: item.val.clone(),
                        uses: item.uses.clone(),
                    };
                }
            })
            .or_insert(RankedOpaque {
                richness: item.richness,
                expr: item.expr,
                val: item.val,
                uses: item.uses,
            });
    }
    for (rec_id, values) in by_rec {
        let mut ranked: Vec<RankedOpaque> = values.into_values().collect();
        ranked.sort_by(|a, b| {
            a.richness
                .cmp(&b.richness)
                .then_with(|| a.expr.cmp(&b.expr))
        });
        let mut order = Vec::with_capacity(ranked.len());
        if !ranked.is_empty() {
            order.push(0);
            if ranked.len() > 1 {
                order.push(ranked.len() - 1);
            }
            for idx in 1..ranked.len().saturating_sub(1) {
                order.push(idx);
            }
        }
        for idx in order {
            let item = &ranked[idx];
            pool.insert(
                rec_id,
                item.val.clone(),
                item.expr.clone(),
                item.uses.clone(),
            );
        }
    }
}

fn build_opaque_pool(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    folder_seeds: &BTreeMap<FolderPath, FolderSeeds>,
    const_seeds_by_key: &BTreeMap<NodeKey, (EvalValue, bool)>,
) -> OpaquePool {
    let mut pool = OpaquePool::default();
    seed_opaque_consts(delivered, &mut pool);
    for _round in 0..MAX_OPAQUE_ROUNDS {
        let mut discovered = Vec::new();
        discover_opaques(
            delivered,
            hooks,
            folder_seeds,
            const_seeds_by_key,
            &pool,
            &mut discovered,
        );
        if discovered.is_empty() {
            break;
        }
        let before = pool.exprs.len();
        insert_discovered_opaques(&mut pool, discovered);
        if pool.exprs.len() == before {
            break;
        }
    }

    pool
}

fn collect_const_seeds(
    delivered: &Interpreted,
    hooks: &impl VectorHooks,
    out: &mut Vec<SynthesizedVector>,
) -> (
    BTreeMap<FolderPath, FolderSeeds>,
    BTreeMap<NodeKey, (EvalValue, bool)>,
) {
    let model = delivered.model();
    let mut folder_seeds: BTreeMap<FolderPath, FolderSeeds> = BTreeMap::new();
    let mut const_seeds_by_key: BTreeMap<NodeKey, (EvalValue, bool)> = BTreeMap::new();
    let mut const_eval = Eval::over(delivered);
    let types = model.signed().types();
    for decl in model.declared_by_design::<kind::Const>() {
        let Some(at_ref) = decl.at() else {
            continue;
        };
        let folder = folder_of_sym(model, decl.id().symbol());
        let is_duration = model.signed().sigs().of(decl.id()).is_ok_and(|&ty_id| {
            let unref = types.ty(ty_id).unrefined().id();
            matches!(
                types.kind(unref),
                TyForm::Base(b) if b.0 == Base::Num(NumBase::Duration)
            )
        });
        if let Some(sound) = decl.sound()
            && let Ok(val) = const_eval.value(sound.root())
        {
            let key = hooks.keyed(at_ref);
            if let Some(k) = key {
                const_seeds_by_key.insert(k, (val.raw().clone(), is_duration));
            }
            collect_value_seeds(
                val.raw(),
                is_duration,
                false,
                folder_seeds.entry(folder.clone()).or_default(),
            );
            if decl.exported()
                && !is_outside_code(model, model.declaration(decl.sym()))
                && !has_restrict_attr(model.declaration(decl.sym()))
            {
                let expected = Plainly(&val.said()).to_string();
                if is_clean_output(model, &expected, val.raw()) {
                    out.push(SynthesizedVector {
                        call: CandidateCall::new(
                            decl.path().to_string(),
                            key,
                            folder,
                            Vec::new(),
                            escape_ident(decl.name().as_str()),
                        ),
                        expected,
                    });
                }
            }
        }
    }
    (folder_seeds, const_seeds_by_key)
}

fn is_outside_code(model: &Modelled, decl: Declared<'_, Any>) -> bool {
    let observed = model.observed_mark();
    let fact = model.fact_mark();
    let outside = model.outside_mark();
    std::iter::successors(Some(decl), Declared::above).any(|ancestor| {
        observed.is_some_and(|mark| ancestor.carries(mark))
            || fact.is_some_and(|mark| ancestor.carries(mark))
            || outside.is_some_and(|mark| ancestor.carries(mark))
            || ancestor.as_kind::<kind::Fn>().is_some_and(|f| f.is_law())
            || ancestor
                .attrs()
                .any(|attr| Word::word(&attr.record().path()).to_string() == "std.world.below")
    })
}

fn is_undecided_root(mut term: TermRef<'_>) -> bool {
    loop {
        match term.form() {
            Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) => term = inner,
            Form::Undecided(_) => return true,
            _ => return false,
        }
    }
}

fn build_fn_seeds(
    key: Option<NodeKey>,
    folder: &FolderPath,
    hooks: &impl VectorHooks,
    folder_seeds: &BTreeMap<FolderPath, FolderSeeds>,
    const_seeds_by_key: &BTreeMap<NodeKey, (EvalValue, bool)>,
) -> FolderSeeds {
    let mut seeds = FolderSeeds::default();
    if let Some(k) = key {
        if let Some(src) = hooks.whole_source(k) {
            extract_source_seeds(src, &mut seeds);
        }
        for target in hooks.reads_under(k) {
            if let Some((val, is_dur)) = const_seeds_by_key.get(&target) {
                collect_value_seeds(val, *is_dur, true, &mut seeds);
            }
        }
    }
    if let Some(fseeds) = folder_seeds.get(folder) {
        seeds.ints.extend(fseeds.ints.iter().copied());
        seeds.durations.extend(fseeds.durations.iter().copied());
        seeds.texts.extend(fseeds.texts.iter().cloned());
    }
    seeds
}

/// Each parameter type with its values.
type Domains = Vec<(TyId, Vec<EvalValue>)>;

/// The values of each parameter type, or the index of the first with none and why.
fn synth_param_domains(
    ctx: &mut SynthCtx<'_, '_>,
    param_tys: &[TyId],
    seeds: &FolderSeeds,
) -> Result<Domains, (usize, Unmade)> {
    let mut param_domains = Vec::with_capacity(param_tys.len());
    for (at, &param_ty) in param_tys.iter().enumerate() {
        let vals = ctx
            .synth_values(param_ty, seeds, 0)
            .map_err(|why| (at, why))?;
        param_domains.push((param_ty, dedup_values(vals)));
    }
    Ok(param_domains)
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
    let mut ctx = SynthCtx::new(delivered, written);
    let param_domains = synth_param_domains(&mut ctx, &op.param_tys(), seeds).ok()?;
    let mut trials = Vec::new();
    let mut seen_exprs = BTreeSet::new();
    for args in build_arg_tuples(&param_domains) {
        let mut uses_set = UseSet::new();
        let Some(formatted_args) = (args.iter().zip(&param_domains))
            .map(|(arg, (ty_id, _))| {
                format_eval_arg(ctx.model, arg, *ty_id, ctx.written, &mut uses_set)
            })
            .collect::<Option<Vec<String>>>()
        else {
            continue;
        };
        let expr = op.call.render(&formatted_args);
        if !seen_exprs.insert(expr.clone()) {
            continue;
        }
        // A method that writes is not called.
        let evaluated = match (!op.call.writes)
            .then(|| ctx.eval.call_callable(op.call.callable, &args, op.at))
        {
            Some(Ok(val)) => {
                let expected = Plainly(&val.said()).to_string();
                is_clean_output(ctx.model, &expected, val.raw())
                    .then(|| (expected, value_richness(ctx.model, val.raw())))
            }
            Some(Err(why)) if past_depth(why.raw()) => continue,
            Some(Err(_)) | None => None,
        };
        trials.push(Trial {
            expr,
            uses: format_use_lines(&uses_set),
            arg_richness: args.iter().map(|arg| value_richness(ctx.model, arg)).sum(),
            evaluated,
        });
    }
    if trials.is_empty() {
        return None;
    }
    Some(OpTrials {
        node_path: op.node_path.clone(),
        key: op.key,
        folder: op.folder.clone(),
        trials,
    })
}

/// Whether the evaluation stopped at the interpreter's call depth bound.
fn past_depth(why: &NoValue) -> bool {
    matches!(why, NoValue::Past(Bound::Depth, _))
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
        Rational::try_from(written).is_ok_and(|n| n == self.0)
    }
}

impl fmt::Display for FixedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said)
    }
}

/// The whole milliseconds of each duration `value` holds, where its type `ty` is a duration or an
/// optional, a list or a set of them; none for a value of any other type.
#[must_use]
pub fn stated_millis(model: &Modelled, value: &ModelValue<'_>, ty: TyId) -> Option<Vec<i128>> {
    if !holds_durations(model, ty) {
        return None;
    }
    (value.raw().literals()?.into_iter())
        .map(|literal| match literal {
            Literal::Num(n) => n.as_int(),
            Literal::Text(_) => None,
        })
        .collect()
}

/// Whether each number a value of the type `ty` holds is a duration.
fn holds_durations(model: &Modelled, ty: TyId) -> bool {
    let types = model.signed().types();
    match types.kind(types.ty(ty).unrefined().id()) {
        TyForm::Base(base) => base.0 == Base::Num(NumBase::Duration),
        TyForm::Optional(held) => holds_durations(model, held.0),
        TyForm::Listed(listed) => holds_durations(model, listed.of),
        _ => false,
    }
}

/// `value`, what the interpreter computes of the body of a `const` of the type `ty` in `model`, in
/// the form a reader of code states a constant in.
#[must_use]
pub fn fixed_value(
    model: &Modelled,
    value: &Result<ModelValue<'_>, ModelNoValue<'_>>,
    ty: TyId,
) -> FixedValue {
    let types = model.signed().types();
    let num = match types.kind(types.ty(ty).unrefined().id()) {
        TyForm::Base(base) => match base.0 {
            Base::Num(num) => Some(num),
            Base::Bool | Base::Chars(_) => None,
        },
        _ => None,
    };
    let value = match value {
        Ok(value) => value,
        Err(why) => {
            return FixedValue {
                form: ValueForm::Unvalued,
                said: Plainly(&why.said()).to_string(),
            };
        }
    };
    let texts = |items: &mut dyn Iterator<Item = &EvalValue>| -> Option<Vec<String>> {
        (items)
            .map(|item| match item {
                ValueOf::Text(text) => Some(text.to_string()),
                _ => None,
            })
            .collect()
    };
    let form = match (value.raw(), num) {
        (ValueOf::Truth(holds), _) => ValueForm::Bool(*holds),
        (ValueOf::Num(n), Some(NumBase::Int)) => {
            n.as_int().map_or(ValueForm::Other, ValueForm::Int)
        }
        (ValueOf::Num(n), Some(NumBase::Duration)) => {
            n.as_int().map_or(ValueForm::Other, ValueForm::Millis)
        }
        (ValueOf::Num(n), Some(NumBase::Ratio)) => ValueForm::Ratio(DesignRatio(*n)),
        (ValueOf::Text(text), _) => ValueForm::Text(text.to_string()),
        (ValueOf::List(items), _) => {
            texts(&mut items.iter()).map_or(ValueForm::Other, ValueForm::Texts)
        }
        (ValueOf::Set(items), _) => (texts(&mut items.iter())).map_or(ValueForm::Other, |texts| {
            ValueForm::TextSet(texts.into_iter().collect())
        }),
        _ => ValueForm::Other,
    };
    FixedValue {
        form,
        said: Plainly(&value.said()).to_string(),
    }
}

/// The generator built no value of a type within its bounds.
struct Unmade;

/// The values the generator builds of a type, never none, or why it builds none.
type Made = Result<Vec<EvalValue>, Unmade>;

/// The type of `field` read of a value of `holder`, at the holder's type arguments.
fn field_ty(model: &Modelled, holder: TyId, field: FieldId) -> Option<TyId> {
    let signed = model.signed();
    (signed.field_ty(holder, field)).or_else(|| signed.sigs().of(field).ok().copied())
}

impl SynthCtx<'_, '_> {
    /// Whether `val` meets `ask`.
    fn meets_ask(&mut self, ask: &fair_types::asks::Ask, val: &EvalValue) -> bool {
        let mv = fair_sema::model::value::ModelValue::new(self.model, val.clone());
        matches!(self.eval.refines(ask, mv), Ok(true))
    }

    fn filter_by_asks(
        &mut self,
        raw: &[EvalValue],
        asks: &[fair_types::asks::Ask],
    ) -> Vec<EvalValue> {
        let mut filtered = Vec::new();
        for val in raw {
            if asks.iter().all(|ask| self.meets_ask(ask, val)) {
                filtered.push(val.clone());
            }
        }
        filtered
    }

    fn synth_values(&mut self, ty_id: TyId, seeds: &FolderSeeds, depth: usize) -> Made {
        let signed = self.model.signed();
        let types = signed.types();
        let asks: Vec<_> = signed
            .asks(ty_id)
            .into_iter()
            .filter(|ask| ask.path.is_empty())
            .collect();
        let unrefined = types.ty(ty_id).unrefined().id();
        let raw = self.synth_unrefined(unrefined, seeds, depth)?;
        if asks.is_empty() {
            return Ok(raw);
        }
        let mut filtered = dedup_values(self.filter_by_asks(&raw, &asks));
        let want = if depth < DEEP_BRANCH_CUTOFF { 2 } else { 1 };
        if filtered.len() < want
            && depth < MAX_SYNTH_DEPTH
            && let TyForm::Record(r) = types.kind(unrefined).clone()
        {
            for val in self.synth_record_satisfying(unrefined, r.of, seeds, depth, &asks, want) {
                if !filtered.contains(&val) {
                    filtered.push(val);
                }
                if filtered.len() >= want {
                    break;
                }
            }
        }
        if filtered.len() < want
            && matches!(types.kind(unrefined), TyForm::Base(b) if b.0 == Base::Chars(Chars::Text))
        {
            let hint_len = filtered.first().and_then(|v| match v {
                ValueOf::Text(t) => Some(t.chars().count()),
                _ => None,
            });
            let lengths: Vec<usize> = hint_len
                .into_iter()
                .filter(|&l| (1..=40).contains(&l))
                .chain(1..=40)
                .collect();
            for len in lengths {
                let candidates = [
                    ValueOf::Text(Box::from("a".repeat(len))),
                    ValueOf::Text(Box::from("b".repeat(len))),
                    ValueOf::Text(Box::from("c".repeat(len))),
                ];
                for val in self.filter_by_asks(&candidates, &asks) {
                    if !filtered.contains(&val) {
                        filtered.push(val);
                    }
                    if filtered.len() >= want {
                        break;
                    }
                }
                if filtered.len() >= want {
                    break;
                }
            }
        }
        if filtered.is_empty() {
            return Err(Unmade);
        }
        Ok(filtered)
    }

    fn synth_listed(
        &mut self,
        kind: CollectionKind,
        of: TyId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Vec<EvalValue> {
        let inner = if depth < DEEP_BRANCH_CUTOFF {
            dedup_values(self.synth_values(of, seeds, depth + 1).unwrap_or_default())
        } else {
            Vec::new()
        };
        match kind {
            CollectionKind::List => {
                let mut out = vec![ValueOf::List(Box::default())];
                if let Some(first) = inner.first().cloned() {
                    out.push(ValueOf::List(Box::from([first.clone()])));
                    if depth <= 2
                        && let Some(second) = inner.get(1).cloned()
                    {
                        out.push(ValueOf::List(Box::from([first, second])));
                    }
                }
                out
            }
            CollectionKind::Set => {
                let mut out = vec![ValueOf::Set(BTreeSet::new())];
                if let Some(first) = inner.first().cloned() {
                    out.push(ValueOf::Set(BTreeSet::from([first.clone()])));
                    if depth <= 2
                        && let Some(second) = inner.get(1).cloned()
                    {
                        out.push(ValueOf::Set(BTreeSet::from([second.clone()])));
                        out.push(ValueOf::Set(BTreeSet::from([first, second])));
                    }
                }
                out
            }
        }
    }

    fn synth_map(
        &mut self,
        key_ty: TyId,
        val_ty: TyId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Vec<EvalValue> {
        let mut out = vec![ValueOf::Map(BTreeMap::new())];
        if depth >= DEEP_BRANCH_CUTOFF {
            return out;
        }
        let keys = dedup_values(
            self.synth_values(key_ty, seeds, depth + 1)
                .unwrap_or_default(),
        );
        let vals = dedup_values(
            self.synth_values(val_ty, seeds, depth + 1)
                .unwrap_or_default(),
        );
        let (Some(k0), Some(v0)) = (keys.first().cloned(), vals.first().cloned()) else {
            return out;
        };
        // Singleton { k0: v0 }.
        out.push(ValueOf::Map(BTreeMap::from([(k0.clone(), v0.clone())])));
        if depth <= 2 {
            // Distinct value under the same key { k0: v1 } for 3-way diff/merge updates & conflicts.
            if let Some(v1) = vals.get(1).cloned() {
                out.push(ValueOf::Map(BTreeMap::from([(k0.clone(), v1.clone())])));
                if let Some(k1) = keys.get(1).cloned() {
                    // Two distinct keys with distinct values { k0: v0, k1: v1 }.
                    out.push(ValueOf::Map(BTreeMap::from([
                        (k0.clone(), v0.clone()),
                        (k1.clone(), v1),
                    ])));
                    if depth == 0 {
                        // Two distinct keys sharing the same value { k0: v0, k1: v0 }.
                        out.push(ValueOf::Map(BTreeMap::from([(k0, v0.clone()), (k1, v0)])));
                    }
                }
            } else if let Some(k1) = keys.get(1).cloned() {
                out.push(ValueOf::Map(BTreeMap::from([(k0, v0.clone()), (k1, v0)])));
            }
        } else if let Some(k1) = keys.get(1).cloned() {
            let v_second = vals.get(1).cloned().unwrap_or_else(|| v0.clone());
            out.push(ValueOf::Map(BTreeMap::from([(k0, v0), (k1, v_second)])));
        }
        dedup_values(out)
    }

    fn synth_unrefined(&mut self, ty_id: TyId, seeds: &FolderSeeds, depth: usize) -> Made {
        let signed = self.model.signed();
        let types = signed.types();
        let form = types.kind(ty_id).clone();
        let made = match form {
            TyForm::Base(b) => match b.0 {
                Base::Bool => Ok(vec![ValueOf::Truth(false), ValueOf::Truth(true)]),
                Base::Num(NumBase::Int) => {
                    Ok(build_int_candidates(&seeds.priority_ints, &seeds.ints))
                }
                Base::Num(NumBase::Duration) => Ok(build_duration_candidates(
                    &seeds.priority_durations,
                    &seeds.durations,
                )),
                Base::Num(NumBase::Ratio) => Ok(vec![
                    ValueOf::Num(Rational::from(0i128)),
                    ValueOf::Num(Rational::from(1i128)),
                ]),
                Base::Num(NumBase::Time) => Err(Unmade),
                Base::Chars(Chars::Text) => {
                    Ok(build_text_candidates(&seeds.priority_texts, &seeds.texts))
                }
                Base::Chars(Chars::Path) => Ok(vec![
                    ValueOf::Text(Box::from("")),
                    ValueOf::Text(Box::from("a/b")),
                    ValueOf::Text(Box::from("c/d")),
                ]),
            },
            TyForm::Quantity(_) => Ok(vec![
                ValueOf::Num(Rational::from(0i128)),
                ValueOf::Num(Rational::from(1i128)),
            ]),
            TyForm::None(_) => Ok(vec![ValueOf::None]),
            TyForm::Optional(opt) => {
                let mut out = vec![ValueOf::None];
                if depth < DEEP_BRANCH_CUTOFF {
                    let take_n = if depth == 0 {
                        4
                    } else if depth <= 2 {
                        2
                    } else {
                        1
                    };
                    let held = self.synth_values(opt.0, seeds, depth + 1);
                    out.extend(held.unwrap_or_default().into_iter().take(take_n));
                }
                Ok(out)
            }
            TyForm::Listed(listed) => Ok(self.synth_listed(listed.kind, listed.of, seeds, depth)),
            TyForm::Map(map) => Ok(self.synth_map(map.key, map.value, seeds, depth)),
            TyForm::Enum(e) => self.synth_enum(ty_id, e.of, seeds, depth),
            TyForm::Record(r) => {
                if depth >= MAX_SYNTH_DEPTH {
                    return Err(Unmade);
                }
                self.synth_record(ty_id, r.of, seeds, depth)
            }
            TyForm::Tuple(tuple) => {
                if depth >= MAX_SYNTH_DEPTH {
                    return Err(Unmade);
                }
                self.synth_tuple(&tuple.0, seeds, depth)
            }
            TyForm::Sum(sum) => self.synth_sum(&sum.0, seeds, depth),
            TyForm::Refined(r) => self.synth_values(r.of, seeds, depth),
            TyForm::Arm(_)
            | TyForm::Opaque(_)
            | TyForm::Param(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => Err(Unmade),
        };
        match made {
            Ok(values) if values.is_empty() => Err(Unmade),
            made => made,
        }
    }

    fn synth_sum(&mut self, arms: &[TyId], seeds: &FolderSeeds, depth: usize) -> Made {
        if depth >= MAX_SYNTH_DEPTH {
            return Err(Unmade);
        }
        let mut out = Vec::new();
        let mut first_why = None;
        for &arm in arms {
            match self.synth_values(arm, seeds, depth + 1) {
                Ok(values) if depth < DEEP_BRANCH_CUTOFF => {
                    for v in values.into_iter().take(2) {
                        if !out.contains(&v) {
                            out.push(v);
                        }
                    }
                }
                Ok(values) => {
                    out.extend(values.into_iter().next());
                    break;
                }
                Err(why) => {
                    first_why.get_or_insert(why);
                }
            }
        }
        if out.is_empty() {
            return Err(first_why.unwrap_or(Unmade));
        }
        Ok(out)
    }

    fn synth_enum(
        &mut self,
        enum_ty: TyId,
        enum_id: EnumId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        if !builds_enum(self.model, enum_id.symbol()) {
            return Err(Unmade);
        }
        if self.active_enums.contains(&enum_id) {
            return Err(Unmade);
        }
        self.active_enums.push(enum_id);
        let signed = self.model.signed();
        let symbols = signed.names().symbols();
        let layouts = signed.names().layouts();
        let variants: Vec<VariantId> = symbols.under::<VariantId>(enum_id).to_vec();
        let mut out = Vec::new();
        if depth >= DEEP_BRANCH_CUTOFF {
            // Prefer a fieldless variant first at deep nesting to avoid unnecessary work.
            for &variant in &variants {
                if !layouts.carries(variant)
                    && let Ok(v) = EvalValue::fieldless(variant, layouts)
                {
                    out.push(v);
                    self.active_enums.pop();
                    return Ok(out);
                }
            }
        }
        let mut first_why = None;
        for variant in variants {
            if !layouts.carries(variant) {
                if let Ok(v) = EvalValue::fieldless(variant, layouts) {
                    out.push(v);
                }
            } else if depth < MAX_SYNTH_DEPTH {
                match self.synth_variant_payloads(enum_ty, variant, seeds, depth + 1) {
                    Ok(values) => {
                        for v in values {
                            if !out.contains(&v) {
                                out.push(v);
                            }
                        }
                    }
                    Err(why) => {
                        first_why.get_or_insert(why);
                    }
                }
            } else {
                first_why.get_or_insert(Unmade);
            }
            if depth >= DEEP_BRANCH_CUTOFF && !out.is_empty() {
                break;
            }
        }
        self.active_enums.pop();
        if out.is_empty() {
            return Err(first_why.unwrap_or(Unmade));
        }
        Ok(out)
    }

    fn synth_variant_payloads(
        &mut self,
        enum_ty: TyId,
        variant: VariantId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        let Some(Ok(field_iter)) = layouts.payload_fields(variant) else {
            return Err(Unmade);
        };
        let fields: Vec<FieldId> = field_iter.collect();
        let per_field_cap = if depth <= 1 { 2 } else { 1 };
        let mut per_field: Vec<(FieldId, Vec<EvalValue>)> = Vec::with_capacity(fields.len());
        for field in fields {
            let vals = self.synth_field(enum_ty, field, seeds, depth)?;
            per_field.push((field, vals.into_iter().take(per_field_cap).collect()));
        }
        let mut out = Vec::new();
        let base: Vec<(FieldId, EvalValue)> = per_field
            .iter()
            .map(|(f, vs)| (*f, vs[0].clone()))
            .collect();
        if let Ok(v) = EvalValue::variant(variant, layouts, base) {
            out.push(v);
        }
        if depth <= 1 && per_field.iter().any(|(_, vs)| vs.len() >= 2) {
            let alt: Vec<(FieldId, EvalValue)> = per_field
                .iter()
                .map(|(f, vs)| (*f, vs[vs.len() - 1].clone()))
                .collect();
            if let Ok(v) = EvalValue::variant(variant, layouts, alt)
                && !out.contains(&v)
            {
                out.push(v);
            }
        }
        if out.is_empty() {
            return Err(Unmade);
        }
        Ok(out)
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
        let Some(ty) = field_ty(self.model, holder, field) else {
            return Err(Unmade);
        };
        let values = self.synth_values(ty, seeds, depth)?;
        Ok(dedup_values(values))
    }

    fn synth_tuple(&mut self, elem_tys: &[TyId], seeds: &FolderSeeds, depth: usize) -> Made {
        let per_elem_cap = match depth {
            0 => 4,
            1..=3 => 2,
            _ => 1,
        };
        let max_tuples = match depth {
            0 => 8,
            1 => 4,
            2..=3 => 2,
            _ => 1,
        };
        let mut per_elem: Vec<Vec<EvalValue>> = Vec::with_capacity(elem_tys.len());
        for &elem_ty in elem_tys {
            let vals = dedup_values(self.synth_values(elem_ty, seeds, depth + 1)?);
            per_elem.push(vals.into_iter().take(per_elem_cap).collect());
        }
        let mut out = Vec::new();
        let base: Vec<EvalValue> = per_elem.iter().map(|vs| vs[0].clone()).collect();
        out.push(ValueOf::Tuple(base.clone().into_boxed_slice()));
        if max_tuples == 1 {
            return Ok(out);
        }
        if per_elem.iter().any(|vs| vs.len() >= 2) {
            let alt = ValueOf::Tuple(
                per_elem
                    .iter()
                    .map(|vs| vs[vs.len() - 1].clone())
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            );
            if !out.contains(&alt) {
                out.push(alt);
            }
        }
        let max_choices = per_elem.iter().map(Vec::len).max().unwrap_or(1);
        for choice in 1..max_choices {
            for (idx, vs) in per_elem.iter().enumerate() {
                if out.len() >= max_tuples {
                    return Ok(out);
                }
                let Some(val) = vs.get(choice) else {
                    continue;
                };
                let mut varied = base.clone();
                varied[idx] = val.clone();
                let tup = ValueOf::Tuple(varied.into_boxed_slice());
                if !out.contains(&tup) {
                    out.push(tup);
                }
            }
        }
        Ok(out)
    }

    /// The pool's values of `rec_id`, an exported opaque record; none for any other record.
    fn pooled(&self, rec_id: RecordId) -> Vec<EvalValue> {
        if !is_exported_opaque_record(self.model, rec_id) {
            return Vec::new();
        }
        (self.written.pool.by_record.get(&rec_id))
            .cloned()
            .unwrap_or_default()
    }

    /// Whether the values of `rec_id` are the pool's alone: the case does not write it as a
    /// literal, or it is being built already, so it holds itself.
    fn pooled_only(&self, rec_id: RecordId) -> bool {
        is_opaque_or_private_record(self.model, rec_id) || self.active_records.contains(&rec_id)
    }

    fn synth_record(
        &mut self,
        rec_ty: TyId,
        rec_id: RecordId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        let mut values = self.pooled(rec_id);
        if self.pooled_only(rec_id) {
            if values.is_empty() {
                return Err(Unmade);
            }
            return Ok(values);
        }
        self.active_records.push(rec_id);
        let built = self.synth_record_inner(rec_ty, rec_id, seeds, depth);
        self.active_records.pop();
        match built {
            Ok(built) => {
                for value in built {
                    if !values.contains(&value) {
                        values.push(value);
                    }
                }
            }
            Err(why) if values.is_empty() => return Err(why),
            Err(_) => {}
        }
        Ok(values)
    }

    fn synth_record_inner(
        &mut self,
        rec_ty: TyId,
        rec_id: RecordId,
        seeds: &FolderSeeds,
        depth: usize,
    ) -> Made {
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        let Some(Ok(field_iter)) = layouts.fields_of(rec_id) else {
            return Err(Unmade);
        };
        let fields: Vec<FieldId> = field_iter.collect();
        if fields.is_empty() {
            return (EvalValue::record(rec_id, layouts, std::iter::empty()))
                .map(|value| vec![value])
                .map_err(|_| Unmade);
        }
        let per_field_cap = match depth {
            0 => 4,
            1..=3 => 2,
            _ => 1,
        };
        let max_records = match depth {
            0 => 8,
            1 => 4,
            2..=3 => 2,
            _ => 1,
        };
        let mut per_field: Vec<(FieldId, Vec<EvalValue>)> = Vec::with_capacity(fields.len());
        for field in fields {
            let vals = self.synth_field(rec_ty, field, seeds, depth + 1)?;
            per_field.push((field, vals.into_iter().take(per_field_cap).collect()));
        }

        let mut out = Vec::new();
        // Base record with first candidate for each field.
        let base: Vec<(FieldId, EvalValue)> = per_field
            .iter()
            .map(|(f, vs)| (*f, vs[0].clone()))
            .collect();
        if let Ok(rec) = EvalValue::record(rec_id, layouts, base.clone()) {
            out.push(rec);
        }
        if max_records == 1 {
            return Ok(out);
        }
        // Opposite corner using the last candidate for every field (covers all-true / all-nonempty).
        if per_field.iter().any(|(_, vs)| vs.len() >= 2) {
            let alt: Vec<(FieldId, EvalValue)> = per_field
                .iter()
                .map(|(f, vs)| (*f, vs[vs.len() - 1].clone()))
                .collect();
            if let Ok(rec) = EvalValue::record(rec_id, layouts, alt)
                && !out.contains(&rec)
            {
                out.push(rec);
            }
        }
        // Single-field variations breadth-first across choice indices so map/set fields get every shape.
        let max_choices = per_field.iter().map(|(_, vs)| vs.len()).max().unwrap_or(1);
        for choice in 1..max_choices {
            for (idx, (f, vs)) in per_field.iter().enumerate() {
                if out.len() >= max_records {
                    return Ok(out);
                }
                let Some(val) = vs.get(choice) else {
                    continue;
                };
                let mut varied = base.clone();
                varied[idx] = (*f, val.clone());
                if let Ok(rec) = EvalValue::record(rec_id, layouts, varied)
                    && !out.contains(&rec)
                {
                    out.push(rec);
                }
            }
        }
        Ok(out)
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
        let pooled = self.pooled(rec_id);
        let mut values: Vec<EvalValue> = (self.filter_by_asks(&pooled, asks).into_iter())
            .take(want)
            .collect();
        if values.len() >= want || self.pooled_only(rec_id) {
            return values;
        }
        self.active_records.push(rec_id);
        for value in self.synth_record_satisfying_inner(rec_ty, rec_id, seeds, depth, asks, want) {
            if values.len() < want && !values.contains(&value) {
                values.push(value);
            }
        }
        self.active_records.pop();
        values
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
        const MAX_CARTESIAN_TRIALS: usize = 64;
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        let Some(Ok(field_iter)) = layouts.fields_of(rec_id) else {
            return Vec::new();
        };
        let fields: Vec<FieldId> = field_iter.collect();
        if fields.is_empty() {
            return Vec::new();
        }
        let per_field_cap = if depth <= 1 { 4 } else { 3 };
        let mut per_field: Vec<(FieldId, Vec<EvalValue>)> = Vec::with_capacity(fields.len());
        for field in fields {
            let Ok(vals) = self.synth_field(rec_ty, field, seeds, depth + 1) else {
                return Vec::new();
            };
            per_field.push((field, vals.into_iter().take(per_field_cap).collect()));
        }
        let mut out = Vec::new();
        let mut try_indices = |this: &mut Self, idxs: &[usize]| -> bool {
            let tuple: Vec<(FieldId, EvalValue)> = per_field
                .iter()
                .zip(idxs)
                .map(|((f, vs), &idx)| (*f, vs[idx].clone()))
                .collect();
            if let Ok(rec) = EvalValue::record(rec_id, layouts, tuple)
                && asks.iter().all(|ask| this.meets_ask(ask, &rec))
                && !out.contains(&rec)
            {
                out.push(rec);
            }
            out.len() >= want
        };

        // First probe diagonal / pairwise-coupled index tuples so 4+ field sum invariants
        // (e.g. `total = a + b + c + d`) do not starve behind rightmost-field odometer cycles.
        if per_field.len() >= 3 {
            let n = per_field.len();
            let max_c = per_field.iter().map(|(_, vs)| vs.len()).max().unwrap_or(1);
            for c in 1..max_c {
                for j in 1..n {
                    if c < per_field[0].1.len() && c < per_field[j].1.len() {
                        let mut idxs = vec![0usize; n];
                        idxs[0] = c;
                        idxs[j] = c;
                        if try_indices(self, &idxs) {
                            return out;
                        }
                    }
                }
                let diag: Vec<usize> = per_field
                    .iter()
                    .map(|(_, vs)| c.min(vs.len().saturating_sub(1)))
                    .collect();
                if try_indices(self, &diag) {
                    return out;
                }
            }
        }

        let mut indices = vec![0usize; per_field.len()];
        for _ in 0..MAX_CARTESIAN_TRIALS {
            if try_indices(self, &indices) {
                break;
            }
            // Advance mixed-radix odometer across field candidate domains.
            let mut pos = per_field.len();
            let mut advanced = false;
            while pos > 0 {
                pos -= 1;
                indices[pos] += 1;
                if indices[pos] < per_field[pos].1.len() {
                    advanced = true;
                    break;
                }
                indices[pos] = 0;
            }
            if !advanced {
                break;
            }
        }
        out
    }
}

fn build_int_candidates(priority_ints: &[i64], seed_ints: &BTreeSet<i64>) -> Vec<EvalValue> {
    let mut vals: Vec<i64> = Vec::new();
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let mut push = |n: i64| {
        if seen.insert(n) {
            vals.push(n);
        }
    };
    for &n in priority_ints {
        if let Some(prev) = n.checked_sub(1) {
            push(prev);
        }
        push(n);
        if let Some(next) = n.checked_add(1) {
            push(next);
        }
    }
    push(0);
    push(1);
    push(2);
    for &n in seed_ints {
        if let Some(prev) = n.checked_sub(1) {
            push(prev);
        }
        push(n);
        if let Some(next) = n.checked_add(1) {
            push(next);
        }
    }
    vals.into_iter()
        .take(MAX_INT_CANDIDATES)
        .map(|n| ValueOf::Num(Rational::from(i128::from(n))))
        .collect()
}

fn build_duration_candidates(
    priority_durations: &[i64],
    seed_durations: &BTreeSet<i64>,
) -> Vec<EvalValue> {
    let mut vals: Vec<i64> = Vec::new();
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let mut push = |n: i64| {
        if n >= 0 && seen.insert(n) {
            vals.push(n);
        }
    };
    push(0);
    for &n in priority_durations {
        if let Some(prev) = n.checked_sub(1) {
            push(prev);
        }
        push(n);
        if let Some(next) = n.checked_add(1) {
            push(next);
        }
    }
    for &n in seed_durations {
        if let Some(prev) = n.checked_sub(1) {
            push(prev);
        }
        push(n);
        if let Some(next) = n.checked_add(1) {
            push(next);
        }
    }
    push(1);
    push(2);
    vals.into_iter()
        .take(MAX_INT_CANDIDATES)
        .map(|n| ValueOf::Num(Rational::from(i128::from(n))))
        .collect()
}

fn build_text_candidates(
    priority_texts: &[String],
    seed_texts: &BTreeSet<String>,
) -> Vec<EvalValue> {
    let mut vals: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for s in priority_texts {
        if s.len() <= 64 && seen.insert(s.clone()) {
            vals.push(s.clone());
        }
    }
    for fallback in ["", "other", "alt"] {
        if seen.insert(fallback.to_owned()) {
            vals.push(fallback.to_owned());
        }
    }
    for s in seed_texts {
        if s.len() <= 64 && seen.insert(s.clone()) {
            vals.push(s.clone());
        }
    }
    vals.into_iter()
        .take(MAX_TEXT_CANDIDATES)
        .map(|s| ValueOf::Text(s.into_boxed_str()))
        .collect()
}

fn build_arg_tuples(domains: &[(TyId, Vec<EvalValue>)]) -> Vec<Vec<EvalValue>> {
    if domains.is_empty() {
        return vec![Vec::new()];
    }
    let product = domains
        .iter()
        .try_fold(1usize, |acc, (_, vs)| acc.checked_mul(vs.len()));
    if let Some(p) = product
        && p <= 64
    {
        let mut tuples = vec![Vec::with_capacity(domains.len())];
        for (_, vs) in domains {
            let mut next = Vec::with_capacity(tuples.len() * vs.len());
            for prefix in &tuples {
                for v in vs {
                    let mut row = prefix.clone();
                    row.push(v.clone());
                    next.push(row);
                }
            }
            tuples = next;
        }
        return tuples;
    }

    let mut out: Vec<Vec<EvalValue>> = Vec::new();
    let base: Vec<EvalValue> = domains.iter().map(|(_, vs)| vs[0].clone()).collect();
    out.push(base.clone());

    let last: Vec<EvalValue> = domains
        .iter()
        .map(|(_, vs)| vs[vs.len() - 1].clone())
        .collect();
    if last != base {
        out.push(last.clone());
    }

    // Vary each parameter independently over base and over last.
    for (idx, (_, vs)) in domains.iter().enumerate() {
        for v in vs {
            if out.len() >= MAX_TRIALS_PER_FN {
                break;
            }
            let mut row = base.clone();
            row[idx] = v.clone();
            if !out.contains(&row) {
                out.push(row);
            }
            if out.len() < MAX_TRIALS_PER_FN && last != base {
                let mut row2 = last.clone();
                row2[idx] = v.clone();
                if !out.contains(&row2) {
                    out.push(row2);
                }
            }
        }
    }

    // Pairwise variations over base to cover mixed-parameter branches.
    'pairs: for i in 0..domains.len() {
        for j in (i + 1)..domains.len() {
            for vi in domains[i].1.iter().skip(1).take(3) {
                for vj in domains[j].1.iter().skip(1).take(3) {
                    if out.len() >= MAX_TRIALS_PER_FN {
                        break 'pairs;
                    }
                    let mut row = base.clone();
                    row[i] = vi.clone();
                    row[j] = vj.clone();
                    if !out.contains(&row) {
                        out.push(row);
                    }
                }
            }
        }
    }

    // For 3-parameter functions (e.g. 3-way merge(base, ours, theirs)), also vary (p1, p2)
    // over a non-empty p0 pivot so update/delete/conflict branches are exercised.
    if domains.len() == 3
        && let Some(pivot0) = domains[0].1.get(1)
    {
        'merge: for v1 in domains[1].1.iter().take(4) {
            for v2 in domains[2].1.iter().take(4) {
                if out.len() >= MAX_TRIALS_PER_FN {
                    break 'merge;
                }
                let row = vec![pivot0.clone(), v1.clone(), v2.clone()];
                if !out.contains(&row) {
                    out.push(row);
                }
            }
        }
    }
    out
}

fn dedup_values(vals: Vec<EvalValue>) -> Vec<EvalValue> {
    let mut out = Vec::with_capacity(vals.len());
    for v in vals {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

fn value_richness(model: &Modelled, val: &EvalValue) -> usize {
    match val {
        ValueOf::Map(pairs) => {
            if pairs.is_empty() {
                0
            } else {
                pairs.len().saturating_mul(2)
                    + pairs
                        .iter()
                        .map(|(k, v)| value_richness(model, k) + value_richness(model, v))
                        .sum::<usize>()
            }
        }
        ValueOf::Set(items) => {
            if items.is_empty() {
                0
            } else {
                items.len()
                    + items
                        .iter()
                        .map(|v| value_richness(model, v))
                        .sum::<usize>()
            }
        }
        ValueOf::List(items) => {
            if items.is_empty() {
                0
            } else {
                items.len()
                    + items
                        .iter()
                        .map(|v| value_richness(model, v))
                        .sum::<usize>()
            }
        }
        ValueOf::Tuple(elems) => elems.iter().map(|v| value_richness(model, v)).sum(),
        ValueOf::Record(fv) => {
            let layouts = model.signed().names().layouts();
            let Some(Ok(fields)) = layouts.fields_of(fv.of()) else {
                return 0;
            };
            fields
                .filter_map(|f| fv.get(f))
                .map(|v| value_richness(model, v))
                .sum()
        }
        ValueOf::Variant(fv) => {
            let layouts = model.signed().names().layouts();
            let field_score: usize = variant_fields(layouts, fv.of())
                .into_iter()
                .flatten()
                .filter_map(|f| fv.get(f))
                .map(|v| value_richness(model, v))
                .sum();
            1 + field_score
        }
        ValueOf::Truth(b) => usize::from(*b),
        ValueOf::Num(n) => usize::from(*n != Rational::from(0i128)),
        ValueOf::Text(t) => usize::from(!t.is_empty()),
        ValueOf::None
        | ValueOf::Node(_)
        | ValueOf::Member(_)
        | ValueOf::Type(_)
        | ValueOf::Check(_)
        | ValueOf::Opaque(_)
        | ValueOf::Provided(_)
        | ValueOf::Answerer(_) => 0,
    }
}

fn select_covering_vectors(evaluated: Vec<CandidateVector<'_>>) -> Vec<CandidateVector<'_>> {
    let mut by_output: BTreeMap<&str, Vec<CandidateVector<'_>>> = BTreeMap::new();
    for item in evaluated {
        by_output.entry(item.expected).or_default().push(item);
    }

    // Partition distinct outputs into non-trivial (rich) and trivial/empty outputs so
    // non-empty map/record outputs are prioritized over trivial empty combinations.
    let mut non_trivial: Vec<(usize, &str, Vec<CandidateVector<'_>>)> = Vec::new();
    let mut trivial: Vec<(&str, Vec<CandidateVector<'_>>)> = Vec::new();
    for (expected, mut group) in by_output {
        // Order witnesses within an output group by (arg_richness, expr) so index 0 is simplest
        // and last is richest, both deterministic.
        group.sort_by(|a, b| {
            a.trial
                .arg_richness
                .cmp(&b.trial.arg_richness)
                .then_with(|| a.trial.expr.cmp(&b.trial.expr))
        });
        let out_rich = group.first().map_or(0, |c| c.output_richness);
        if out_rich > 0 {
            non_trivial.push((out_rich, expected, group));
        } else {
            trivial.push((expected, group));
        }
    }
    non_trivial.sort_by(|a, b| Reverse(a.0).cmp(&Reverse(b.0)).then_with(|| a.1.cmp(b.1)));

    // Reserve up to 1 slot for a trivial/base-case output when non-trivial outputs alone fill
    // MAX_DISTINCT_OUTPUT_VECTORS, so base cases stay covered without starving non-empty outputs.
    let mut ordered_groups: Vec<Vec<CandidateVector<'_>>> = Vec::new();
    let non_trivial_cap = if !trivial.is_empty() && non_trivial.len() >= MAX_DISTINCT_OUTPUT_VECTORS
    {
        MAX_DISTINCT_OUTPUT_VECTORS - 1
    } else {
        MAX_DISTINCT_OUTPUT_VECTORS
    };
    for (_, _, group) in non_trivial.into_iter().take(non_trivial_cap) {
        ordered_groups.push(group);
    }
    for (_, group) in trivial {
        if ordered_groups.len() >= MAX_DISTINCT_OUTPUT_VECTORS {
            break;
        }
        ordered_groups.push(group);
    }

    let mut chosen = Vec::new();
    // Round 1: one witness per distinct output; prefer the richest non-empty witness when
    // available so map/set functions show non-trivial inputs first.
    for group in &ordered_groups {
        if chosen.len() >= MAX_DISTINCT_OUTPUT_VECTORS {
            break;
        }
        let pick = if group.last().is_some_and(|c| c.trial.arg_richness > 0) {
            group.last()
        } else {
            group.first()
        };
        if let Some(item) = pick {
            chosen.push(*item);
        }
    }
    // Round 2: one contrasting witness per output up to MAX_VECTORS_PER_FN.
    for group in &ordered_groups {
        if chosen.len() >= MAX_VECTORS_PER_FN {
            break;
        }
        if group.len() >= MAX_PER_OUTPUT {
            let pick = if group.last().is_some_and(|c| c.trial.arg_richness > 0) {
                group.first()
            } else {
                group.last()
            };
            if let Some(item) = pick
                && !chosen.iter().any(|c| c.trial.expr == item.trial.expr)
            {
                chosen.push(*item);
            }
        }
    }
    chosen
}

fn collect_value_seeds(
    val: &EvalValue,
    is_duration: bool,
    priority: bool,
    seeds: &mut FolderSeeds,
) {
    match val {
        ValueOf::Num(n) => {
            if let Some(i) = n.as_int()
                && let Ok(i) = i64::try_from(i)
            {
                if is_duration {
                    if priority {
                        seeds.push_priority_duration(i);
                    } else {
                        seeds.durations.insert(i);
                    }
                } else if priority {
                    seeds.push_priority_int(i);
                } else {
                    seeds.ints.insert(i);
                }
            }
        }
        ValueOf::Text(t) => {
            if priority {
                seeds.push_priority_text(t.to_string());
            } else {
                seeds.texts.insert(t.to_string());
            }
        }
        ValueOf::List(items) => {
            for item in items {
                collect_value_seeds(item, is_duration, priority, seeds);
            }
        }
        ValueOf::Tuple(elems) => {
            for elem in elems {
                collect_value_seeds(elem, is_duration, priority, seeds);
            }
        }
        ValueOf::Set(items) => {
            for item in items {
                collect_value_seeds(item, is_duration, priority, seeds);
            }
        }
        ValueOf::Map(pairs) => {
            for (k, v) in pairs {
                collect_value_seeds(k, is_duration, priority, seeds);
                collect_value_seeds(v, is_duration, priority, seeds);
            }
        }
        _ => {}
    }
}

fn extract_source_seeds(src: &str, seeds: &mut FolderSeeds) {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let mut s = String::new();
            let mut valid = true;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    match bytes[i + 1] {
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        _ => valid = false,
                    }
                    i += 2;
                } else if bytes[i] == b'{' || bytes[i] == b'}' {
                    valid = false;
                    i += 1;
                } else {
                    s.push(bytes[i] as char);
                    i += 1;
                }
            }
            if i < bytes.len() && bytes[i] == b'"' {
                i += 1;
                if valid {
                    seeds.push_priority_text(s);
                }
            }
            continue;
        }
        let prev_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if !prev_ident && bytes[i].is_ascii_digit() {
            let neg =
                i > 0 && bytes[i - 1] == b'-' && (i == 1 || !bytes[i - 2].is_ascii_alphanumeric());
            let start = i;
            let mut digits = String::new();
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                if bytes[i] != b'_' {
                    digits.push(bytes[i] as char);
                }
                i += 1;
            }
            let unit_start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let unit = &src[unit_start..i];
            let followed_by_dot = unit_start < bytes.len() && bytes[unit_start] == b'.';
            if !followed_by_dot
                && unit_start > start
                && let Ok(n) = digits.parse::<i64>()
            {
                let signed_n = if neg { -n } else { n };
                match unit {
                    "" => seeds.push_priority_int(signed_n),
                    "ms" => seeds.push_priority_duration(signed_n),
                    "s" => {
                        if let Some(ms) = signed_n.checked_mul(1_000) {
                            seeds.push_priority_duration(ms);
                        }
                    }
                    "m" => {
                        if let Some(ms) = signed_n.checked_mul(60_000) {
                            seeds.push_priority_duration(ms);
                        }
                    }
                    "h" => {
                        if let Some(ms) = signed_n.checked_mul(3_600_000) {
                            seeds.push_priority_duration(ms);
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        i += 1;
    }
}

fn is_exported_opaque_record(model: &Modelled, rec_id: RecordId) -> bool {
    let names = model.signed().names();
    names.symbols().get(rec_id.symbol()).exported()
        && names
            .files()
            .node(names.symbols().at(rec_id))
            .is_some_and(|node| node.head().is_ok_and(fair_syntax::InStore::is_opaque))
}

fn is_opaque_or_private_record(model: &Modelled, rec_id: RecordId) -> bool {
    let names = model.signed().names();
    if !names.symbols().get(rec_id.symbol()).exported() {
        return true;
    }
    names
        .files()
        .node(names.symbols().at(rec_id))
        .is_some_and(|node| node.head().is_ok_and(fair_syntax::InStore::is_opaque))
}

fn contains_opaque_or_private_type(model: &Modelled, val: &EvalValue) -> bool {
    match val {
        ValueOf::Truth(_) | ValueOf::Num(_) | ValueOf::Text(_) | ValueOf::None => false,
        ValueOf::Record(fv) => {
            is_opaque_or_private_record(model, fv.of())
                || fv
                    .iter()
                    .any(|(_, field_val)| contains_opaque_or_private_type(model, field_val))
        }
        ValueOf::Variant(fv) => {
            let symbols = model.signed().names().symbols();
            let enum_sym = symbols.owner(fv.of()).symbol();
            !symbols.get(enum_sym).exported()
                || fv
                    .iter()
                    .any(|(_, field_val)| contains_opaque_or_private_type(model, field_val))
        }
        ValueOf::List(items) => items
            .iter()
            .any(|item| contains_opaque_or_private_type(model, item)),
        ValueOf::Tuple(elems) => elems
            .iter()
            .any(|elem| contains_opaque_or_private_type(model, elem)),
        ValueOf::Set(items) => items
            .iter()
            .any(|item| contains_opaque_or_private_type(model, item)),
        ValueOf::Map(pairs) => pairs.iter().any(|(k, v)| {
            contains_opaque_or_private_type(model, k) || contains_opaque_or_private_type(model, v)
        }),
        ValueOf::Node(_)
        | ValueOf::Member(_)
        | ValueOf::Type(_)
        | ValueOf::Check(_)
        | ValueOf::Opaque(_)
        | ValueOf::Provided(_)
        | ValueOf::Answerer(_) => true,
    }
}

fn is_clean_output(model: &Modelled, expected: &str, val: &EvalValue) -> bool {
    if expected.is_empty() || expected.contains('#') {
        return false;
    }
    !contains_opaque_or_private_type(model, val)
}

fn folder_of_sym(model: &Modelled, sym: Sym) -> FolderPath {
    let path = model.signed().names().symbols().path(sym);
    let steps = path.steps();
    if steps.len() <= 1 {
        FolderPath::top()
    } else {
        FolderPath::of(steps[..steps.len() - 1].iter().cloned())
    }
}

fn escape_ident(name: &str) -> String {
    if name.parse::<Kw>().is_ok() {
        format!("`{name}`")
    } else {
        name.to_owned()
    }
}

fn escape_fair_text(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '{' | '}' => return None,
            c if c.is_control() => return None,
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}

fn record_use_if_needed(
    def_folder: FolderPath,
    name: &str,
    fn_folder: Option<&FolderPath>,
    uses: &mut BTreeSet<(FolderPath, String)>,
) {
    if !def_folder.names().is_empty() && fn_folder != Some(&def_folder) {
        uses.insert((def_folder, name.to_owned()));
    }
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
    let signed = model.signed();
    let symbols = signed.names().symbols();
    let types = signed.types();
    let mut holder = types.ty(ty_id).unrefined().id();
    if let TyForm::Optional(inner) = types.kind(holder)
        && !matches!(val, ValueOf::None)
    {
        holder = types.ty(inner.0).unrefined().id();
    }
    // A value of a sum is written as a value of the arm it is of.
    if let TyForm::Sum(sum) = types.kind(holder) {
        let layouts = signed.names().layouts();
        let arm = (sum.0.iter())
            .find(|arm| matches!(val.is_of(types, **arm, symbols, layouts), Ok(true)))?;
        return format_eval_arg(model, val, *arm, written, uses);
    }
    let unrefined = types.kind(holder).clone();

    match val {
        ValueOf::Truth(b) => Some(if *b { "true" } else { "false" }.to_owned()),
        ValueOf::Num(n) => {
            if let TyForm::Quantity(q) = unrefined {
                let unit_name = symbols.get(q.0.symbol()).name().as_str();
                return Some(format!("{n}{unit_name}"));
            }
            if matches!(unrefined, TyForm::Base(b) if b.0 == Base::Num(NumBase::Duration)) {
                return Some(format!("{n}ms"));
            }
            Some(n.to_string())
        }
        ValueOf::Text(t) => escape_fair_text(t),
        ValueOf::None => Some("none".to_owned()),
        ValueOf::List(items) => format_eval_collection(
            model,
            CollectionKind::List,
            items.iter(),
            ty_id,
            &unrefined,
            written,
            uses,
        ),
        ValueOf::Set(items) => format_eval_collection(
            model,
            CollectionKind::Set,
            items.iter(),
            ty_id,
            &unrefined,
            written,
            uses,
        ),
        ValueOf::Map(pairs) => format_eval_map(model, pairs, ty_id, &unrefined, written, uses),
        ValueOf::Variant(fv) => {
            let variant_id = fv.of();
            let enum_sym = symbols.owner(variant_id).symbol();
            if !builds_enum(model, enum_sym) {
                return None;
            }
            let enum_name = symbols.get(enum_sym).name().as_str();
            let var_name = symbols.get(variant_id.symbol()).name().as_str();
            record_use_if_needed(
                folder_of_sym(model, enum_sym),
                enum_name,
                written.folder,
                uses,
            );
            let head = format!("{}.{}", escape_ident(enum_name), escape_ident(var_name));
            format_fields(
                model,
                (&head, holder),
                fv,
                variant_fields(signed.names().layouts(), variant_id)?,
                written,
                uses,
            )
        }
        ValueOf::Record(fv) => format_eval_record(model, val, holder, fv, written, uses),
        ValueOf::Tuple(elems) => {
            let elem_tys = if let TyForm::Tuple(t) = &unrefined {
                &t.0[..]
            } else {
                types.ty(ty_id).tuple_arm(elems.len())?.1
            };
            if elem_tys.len() != elems.len() {
                return None;
            }
            let mut parts = Vec::with_capacity(elems.len());
            for (elem, &elem_ty) in elems.iter().zip(elem_tys) {
                parts.push(format_eval_arg(model, elem, elem_ty, written, uses)?);
            }
            Some(format!("({})", parts.join(", ")))
        }
        _ => None,
    }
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
    let signed = model.signed();
    let symbols = signed.names().symbols();
    let rec_id = fv.of();
    if is_exported_opaque_record(model, rec_id)
        && let Some((expr, req_uses)) = written.pool.exprs.get(&(rec_id, val.clone()))
    {
        for (def_folder, name) in req_uses {
            record_use_if_needed(def_folder.clone(), name, written.folder, uses);
        }
        return Some(expr.clone());
    }
    if is_opaque_or_private_record(model, rec_id) {
        return None;
    }
    let rec_name = symbols.get(rec_id.symbol()).name().as_str();
    record_use_if_needed(
        folder_of_sym(model, rec_id.symbol()),
        rec_name,
        written.folder,
        uses,
    );
    let head = escape_ident(rec_name);
    let fields: Vec<FieldId> = signed.names().layouts().fields_of(rec_id)?.ok()?.collect();
    format_fields(model, (&head, holder), fv, fields, written, uses)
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
    let types = model.signed().types();
    if kind.is_set()
        && items.len() == 0
        && types
            .ty(ty_id)
            .collection_arm(CollectionKind::Set)
            .is_none()
    {
        return None;
    }
    let elem_ty = if let TyForm::Listed(l) = unrefined {
        l.of
    } else {
        types.ty(ty_id).collection_arm(kind)?.1
    };
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        parts.push(format_eval_arg(model, item, elem_ty, written, uses)?);
    }
    match kind {
        CollectionKind::List => Some(format!("[{}]", parts.join(", "))),
        CollectionKind::Set => Some(format!("{{{}}}", parts.join(", "))),
    }
}

fn format_eval_map(
    model: &Modelled,
    pairs: &BTreeMap<EvalValue, EvalValue>,
    ty_id: TyId,
    unrefined: &TyForm,
    written: WrittenIn<'_>,
    uses: &mut UseSet,
) -> Option<String> {
    let types = model.signed().types();
    let (key_ty, val_ty) = if let TyForm::Map(m) = unrefined {
        (m.key, m.value)
    } else {
        let (_, k, v) = types.ty(ty_id).map_arm()?;
        (k, v)
    };
    if pairs.is_empty() {
        let ty = types.ty(ty_id);
        let empty_reads_as_map = ty.reads_empty_map()
            || (ty.map_arm().is_some() && ty.collection_arm(CollectionKind::Set).is_none());
        return empty_reads_as_map.then(|| "{}".to_owned());
    }
    let mut parts = Vec::with_capacity(pairs.len());
    for (k, v) in pairs {
        let rk = format_eval_arg(model, k, key_ty, written, uses)?;
        let rv = format_eval_arg(model, v, val_ty, written, uses)?;
        parts.push(format!("{rk}: {rv}"));
    }
    Some(format!("{{{}}}", parts.join(", ")))
}

fn variant_fields(layouts: &Layouts, variant: VariantId) -> Option<Vec<FieldId>> {
    if !layouts.carries(variant) {
        return Some(Vec::new());
    }
    Some(layouts.payload_fields(variant)?.ok()?.collect())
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
    if fields.is_empty() {
        return Some(head.to_owned());
    }
    let signed = model.signed();
    let symbols = signed.names().symbols();
    let mut buf = format!("{head} {{ ");
    for (idx, field) in fields.into_iter().enumerate() {
        if idx > 0 {
            buf.push_str(", ");
        }
        let field_ty = field_ty(model, holder, field)?;
        let val = fv.get(field)?;
        let rendered = format_eval_arg(model, val, field_ty, written, uses)?;
        let fname = escape_ident(symbols.get(field.symbol()).name().as_str());
        let _ = write!(buf, "{fname} = {rendered}");
    }
    buf.push_str(" }");
    Some(buf)
}

fn format_use_lines(uses: &BTreeSet<(FolderPath, String)>) -> Vec<String> {
    let mut by_folder: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (folder, name) in uses {
        let dotted = folder
            .names()
            .iter()
            .map(fair_base::Name::as_str)
            .collect::<Vec<_>>()
            .join(".");
        by_folder
            .entry(dotted)
            .or_default()
            .push(escape_ident(name));
    }
    by_folder
        .into_iter()
        .map(|(folder, names)| format!("use {folder} {{ {} }}", names.join(", ")))
        .collect()
}
