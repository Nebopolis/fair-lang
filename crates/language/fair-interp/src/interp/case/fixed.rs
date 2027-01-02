//! Inputs and fields fixed by a question's condition (`x = e`, `e = x`,
//! `x.f = e`, `b` / `¬ b`, or a `match` / `is` pattern), ordered without cycles.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use fair_lang_base::Rational;
use fair_names::symbols::{FieldId, Holder, Sym, VariantId};
use fair_sema::model::Modelled;
use fair_terms::{
    Binder, Constructed, Domain, Form, LocalRef, Logic, Operation, Pat, PatRef, TermRef, Test,
    Written,
};
use fair_types::kind::{Base, EnumHeld, TyForm, TyId, kinds};
use fair_types::provide::Provisions;
use fair_value::{Common, EvalValue, ValueOf};

use super::super::atom::{Atom, AtomOf};
use super::super::forms::skolem_plan;
use super::super::interpreted::Interpreted;
use super::super::session::{Asker, BoundLocals, Interpreting, LocalBound, Session, Trusted};
use super::super::trial::{ClaimRule, Gives};
use super::{Asked, Case};
use crate::eval::{DesignStated, Evaluator};

const COUNT_DEPTH: usize = 4;

type FieldMap<T> = HashMap<Sym, HashMap<Vec<FieldId>, T>>;
type LocalEntry<'m> = (LocalRef<'m>, Sym, Option<(TyId, Rc<Provisions>)>);

#[derive(Clone)]
enum FixedExpr<'m> {
    Term(TermRef<'m>),
    Value(EvalValue),
}

/// Evaluated whole/field values (empty path = whole input) and enum variants.
#[derive(Default)]
pub(super) struct FixedParts {
    pub(super) fields: HashMap<Vec<FieldId>, EvalValue>,
    pub(super) variants: HashMap<Vec<FieldId>, VariantId>,
}

/// Runtime context held on `Case` to evaluate fixing expressions lazily.
pub(super) struct FixedEval<'m> {
    within: &'m Interpreted,
    asker: Asker,
    trusted: Trusted,
    inputs: FixedInputs<'m>,
}

#[derive(Default)]
struct FixedInputs<'m> {
    fields: FieldMap<FixedExpr<'m>>,
    variants: FieldMap<VariantId>,
    locals: Vec<LocalEntry<'m>>,
    aliases: Vec<(Sym, Sym, Vec<FieldId>)>,
    forbidden: BTreeSet<Sym>,
    deps: HashMap<Sym, BTreeSet<Sym>>,
}

impl<'m> FixedEval<'m> {
    pub(super) fn of(
        within: &'m Interpreted,
        asked: Asked<'_, 'm>,
        who: Asker,
        trusted: Trusted,
    ) -> Option<Rc<Self>> {
        let inputs = FixedInputs::of(within, asked);
        (!inputs.fields.is_empty() || !inputs.variants.is_empty()).then(|| {
            Rc::new(FixedEval {
                within,
                asker: who,
                trusted,
                inputs,
            })
        })
    }

    pub(super) fn resolve(&self, case: &Case<'m>, sym: Sym) -> Option<FixedParts> {
        let fields: HashMap<_, _> = self
            .inputs
            .fields
            .get(&sym)
            .into_iter()
            .flatten()
            .filter_map(|(path, expr)| Some((path.clone(), self.eval_expr(case, expr)?)))
            .collect();
        let variants = self.inputs.variants.get(&sym).cloned().unwrap_or_default();
        (!fields.is_empty() || !variants.is_empty()).then_some(FixedParts { fields, variants })
    }

    fn eval_expr(&self, case: &Case<'m>, expr: &FixedExpr<'m>) -> Option<EvalValue> {
        let term = match expr {
            FixedExpr::Value(val) => return Some(val.clone()),
            FixedExpr::Term(term) => *term,
        };
        let mut w = Evaluator::new(DesignStated);
        let mut s =
            Interpreting::over(self.within, self.asker, self.trusted).at_case(Some(case.clone()));
        let bound: BoundLocals<'m, Evaluator<'m, DesignStated>> = self
            .inputs
            .locals
            .iter()
            .map(|(local, sym, prov)| {
                let atom = Atom::of(AtomOf::Local(*sym));
                let bound = match prov {
                    None => LocalBound::Place(atom),
                    Some((ty, by)) => LocalBound::Provided(atom, *ty, Rc::clone(by)),
                };
                (*local, bound)
            })
            .collect();
        let meant = s.scoped(bound, |s| s.meant(term, &mut w));
        Session::whole_of(meant).ok()
    }
}

/// Whether `asked` has at most `short` values once fixed inputs and fields are
/// applied, no direct unbounded type binder, and no open unbodied calls.
pub(super) fn is_whole_and_short(within: &Interpreted, asked: Asked<'_, '_>, short: usize) -> bool {
    let model = within.model();
    let (inputs, terms): (Vec<(Sym, TyId)>, Vec<TermRef<'_>>) = match asked {
        Asked::Inputs(trial, _) => {
            let Gives::Body(root) = trial.gives else {
                return false;
            };
            let terms = match trial.rule {
                ClaimRule::Contract(r) => [root, r.then()].into_iter().chain(r.when()).collect(),
                ClaimRule::Body(body) => vec![root, body],
            };
            (trial.params().collect(), terms)
        }
        Asked::Rule(rule, _) => {
            let Some(plan) = skolem_plan(rule) else {
                return false;
            };
            let inputs = plan
                .vars
                .iter()
                .map(|(v, ty, _)| (v.symbol(), *ty))
                .collect();
            let terms = plan.guards.into_iter().chain([plan.body]).collect();
            (inputs, terms)
        }
        _ => return false,
    };
    let fixes = FixedInputs::of(within, asked);
    let mut path = Vec::new();
    let fits = inputs
        .into_iter()
        .try_fold(1usize, |total, (sym, ty)| {
            let n = cardinality(model, Some((&fixes, sym)), ty, &mut path, 0, short)?;
            total.checked_mul(n).filter(|&next| next <= short)
        })
        .is_some();
    if !fits {
        return false;
    }
    let has_open_binder = terms
        .iter()
        .copied()
        .flat_map(TermRef::descendants)
        .any(|t| {
            matches!(
                t.form(),
                Form::Binder(
                    Binder::Value {
                        over: Domain::Type(ty),
                        ..
                    } | Binder::ByKeys {
                        over: Domain::Type(ty),
                        ..
                    }
                ) if cardinality(model, None, ty, &mut Vec::new(), 0, short).is_none()
            )
        });
    !has_open_binder && model.open_reads(terms).is_empty()
}

fn cardinality(
    model: &Modelled,
    fixed: Option<(&FixedInputs<'_>, Sym)>,
    ty: TyId,
    path: &mut Vec<FieldId>,
    depth: usize,
    short: usize,
) -> Option<usize> {
    if fixed.is_some_and(|(fx, sym)| fx.fields.get(&sym).is_some_and(|m| m.contains_key(path))) {
        return Some(1);
    }
    if depth > COUNT_DEPTH {
        return None;
    }
    let signed = model.signed();
    let (types, layouts) = (signed.types(), signed.names().layouts());
    let bare = types.unrefined(ty);
    let prod = |fields: Vec<FieldId>, path: &mut Vec<FieldId>| -> Option<usize> {
        fields.into_iter().try_fold(1usize, |acc, field| {
            path.push(field);
            let n = cardinality(
                model,
                fixed,
                signed.field_ty(bare, field)?,
                path,
                depth + 1,
                short,
            );
            path.pop();
            acc.checked_mul(n?).filter(|&p| p <= short)
        })
    };
    let count = match types.kind(bare) {
        TyForm::Base(kinds::BaseOf(Base::Bool)) => 2,
        TyForm::None(_) => 1,
        TyForm::Optional(kinds::Optional(of)) => {
            cardinality(model, fixed, *of, path, depth + 1, short)?.checked_add(1)?
        }
        TyForm::Record(f) => prod(layouts.fields_of(f.of)?.ok()?.collect(), path)?,
        TyForm::Arm(kinds::ArmOf(v)) => prod(layouts.payload_fields(*v)?.ok()?.collect(), path)?,
        TyForm::Enum(f) => {
            let one = fixed.and_then(|(fx, sym)| fx.variants.get(&sym)?.get(path).copied());
            let vs: Vec<_> = match (one, &f.held) {
                (Some(v), _) => vec![v],
                (None, EnumHeld::All) => signed.names().symbols().variants(f.of).to_vec(),
                (None, EnumHeld::Only(some)) => some.to_vec(),
            };
            vs.into_iter().try_fold(0usize, |sum, v| {
                sum.checked_add(prod(layouts.payload_fields(v)?.ok()?.collect(), path)?)
                    .filter(|&s| s <= short)
            })?
        }
        TyForm::Tuple(kinds::Tuple(xs)) => xs.iter().try_fold(1usize, |p, &t| {
            p.checked_mul(cardinality(
                model,
                None,
                t,
                &mut Vec::new(),
                depth + 1,
                short,
            )?)
            .filter(|&p| p <= short)
        })?,
        TyForm::Sum(kinds::Sum(xs)) => xs.iter().try_fold(0usize, |s, &t| {
            s.checked_add(cardinality(
                model,
                None,
                t,
                &mut Vec::new(),
                depth + 1,
                short,
            )?)
            .filter(|&s| s <= short)
        })?,
        _ => return None,
    };
    (count <= short).then_some(count)
}

impl<'m> FixedInputs<'m> {
    fn of(within: &'m Interpreted, asked: Asked<'_, 'm>) -> FixedInputs<'m> {
        let model = within.model();
        let mut out = FixedInputs::default();
        match asked {
            Asked::Inputs(trial, _) => {
                for p in &trial.params {
                    if let Some(local) = p.locals[1] {
                        out.locals.push((
                            local,
                            p.symbol,
                            p.provided.clone().map(|by| (p.ty, Rc::new(by))),
                        ));
                    }
                }
                if let Some(r) = trial.result {
                    out.forbidden.insert(r.symbol());
                }
                let (mut guards, mut cur) = match trial.rule {
                    ClaimRule::Contract(r) => (r.when().into_iter().collect(), r.then()),
                    ClaimRule::Body(body) => (Vec::new(), body),
                };
                while let Form::Op(Operation::Logic(Logic::Implies, [l, r])) = cur.form() {
                    guards.push(l);
                    cur = r;
                }
                for g in guards {
                    out.collect_guard(model, g);
                }
            }
            Asked::Rule(rule, _) => {
                if let Some(plan) = skolem_plan(rule) {
                    out.locals
                        .extend(plan.vars.iter().map(|&(v, ..)| (v, v.symbol(), None)));
                    for g in plan.guards {
                        out.collect_guard(model, g);
                    }
                }
            }
            _ => {}
        }
        out
    }

    fn collect_guard(&mut self, model: &'m Modelled, guard: TermRef<'m>) {
        for conjunct in guard.conjuncts() {
            match conjunct.form() {
                Form::Op(Operation::Equal(Common::At(_), _, [l, r])) => {
                    for (side, other) in [(l, r), (r, l)] {
                        if let Some((sym, path)) = self.target_of(side)
                            && let Some(deps) = self.term_deps(other)
                            && self.add(sym, path, FixedExpr::Term(other), &deps)
                        {
                            break;
                        }
                    }
                }
                Form::Op(Operation::Not { of, .. }) => {
                    if let Some((sym, path)) = self.target_of(of) {
                        self.add_val(sym, path, EvalValue::Truth(false));
                    }
                }
                Form::Takes(pairs) => {
                    for (s, p) in pairs {
                        if let Some((sym, path)) = self.target_of(s) {
                            self.collect_pat(model, sym, path, p);
                        }
                    }
                }
                Form::Match(subjects, arms) => {
                    let mut live = arms
                        .iter()
                        .filter(|a| !matches!(a.value.form(), Form::Known(Written::Truth(false))));
                    if let (Some(arm), None) = (live.next(), live.next())
                        && !arm.pats.is_empty()
                    {
                        for (&s, &p) in subjects.iter().zip(arm.pats.iter()) {
                            if let Some((sym, path)) = self.target_of(s) {
                                self.collect_pat(model, sym, path, p);
                            }
                        }
                        if let Some(when) = arm.when {
                            self.collect_guard(model, when);
                        }
                        self.collect_guard(model, arm.value);
                    }
                }
                _ => {
                    let bare = model.signed().types().unrefined(conjunct.ty());
                    if matches!(
                        model.signed().types().kind(bare),
                        TyForm::Base(kinds::BaseOf(Base::Bool))
                    ) && let Some((sym, path)) = self.target_of(conjunct)
                    {
                        self.add_val(sym, path, EvalValue::Truth(true));
                    }
                }
            }
        }
    }

    fn collect_pat(&mut self, model: &'m Modelled, sym: Sym, path: Vec<FieldId>, pat: PatRef<'m>) {
        if let Some(val) = pat_value(model, pat) {
            self.add_val(sym, path, val);
            return;
        }
        match pat.form() {
            Pat::Bind(local) => self.aliases.push((local.symbol(), sym, path)),
            Pat::Any(ps) if ps.len() == 1 => self.collect_pat(model, sym, path, ps[0]),
            Pat::Test(Test::Value(t), _) => {
                if let Some(deps) = self.term_deps(t) {
                    self.add(sym, path, FixedExpr::Term(t), &deps);
                }
            }
            Pat::Test(Test::Arm(constructed, fields), _) => {
                if let Constructed::Variant(v) = constructed {
                    self.variants
                        .entry(sym)
                        .or_default()
                        .entry(path.clone())
                        .or_insert(v);
                }
                for (field, sub) in fields {
                    let mut next = path.clone();
                    next.push(field);
                    self.collect_pat(model, sym, next, sub);
                }
            }
            Pat::Test(Test::InType(opt_local, ty), _) => {
                if let Some(local) = opt_local {
                    self.aliases.push((local.symbol(), sym, path.clone()));
                }
                let bare = model.signed().types().unrefined(ty);
                if matches!(model.signed().types().kind(bare), TyForm::None(_)) {
                    self.add_val(sym, path, EvalValue::None);
                }
            }
            _ => {}
        }
    }

    fn target_of(&self, mut cur: TermRef<'m>) -> Option<(Sym, Vec<FieldId>)> {
        loop {
            match cur.form() {
                Form::Narrowed(of) => cur = of,
                Form::Op(Operation::Coerce(how, of)) if !how.changes_value() => cur = of,
                _ => break,
            }
        }
        match cur.form() {
            Form::Local(local) => {
                let key = local.symbol();
                (self.aliases.iter().rev())
                    .find(|(l, ..)| *l == key)
                    .map(|(_, s, p)| (*s, p.clone()))
                    .or_else(|| {
                        self.locals
                            .iter()
                            .find(|(l, _, p)| l.symbol() == key && p.is_none())
                            .map(|(_, s, _)| (*s, Vec::new()))
                    })
            }
            Form::Op(Operation::Field(field, of)) => {
                let (sym, mut path) = self.target_of(of)?;
                path.push(field);
                Some((sym, path))
            }
            _ => None,
        }
    }

    fn term_deps(&self, term: TermRef<'m>) -> Option<BTreeSet<Sym>> {
        if term.reads_state() {
            return None;
        }
        let mut deps = BTreeSet::new();
        for local in term.reads_locals()? {
            let key = local.symbol();
            if self.forbidden.contains(&key) {
                return None;
            }
            let (_, sym, _) = self.locals.iter().find(|(l, ..)| l.symbol() == key)?;
            deps.insert(*sym);
        }
        Some(deps)
    }

    fn add_val(&mut self, sym: Sym, path: Vec<FieldId>, val: EvalValue) {
        self.add(sym, path, FixedExpr::Value(val), &BTreeSet::new());
    }

    fn add(
        &mut self,
        sym: Sym,
        path: Vec<FieldId>,
        expr: FixedExpr<'m>,
        rhs_deps: &BTreeSet<Sym>,
    ) -> bool {
        if self.fields.get(&sym).is_some_and(|m| m.contains_key(&path))
            || rhs_deps.contains(&sym)
            || self.would_cycle(sym, rhs_deps)
        {
            return false;
        }
        self.deps.entry(sym).or_default().extend(rhs_deps);
        self.fields.entry(sym).or_default().insert(path, expr);
        true
    }

    fn would_cycle(&self, target: Sym, rhs_deps: &BTreeSet<Sym>) -> bool {
        let (mut seen, mut stack) = (
            BTreeSet::new(),
            rhs_deps.iter().copied().collect::<Vec<_>>(),
        );
        while let Some(cur) = stack.pop() {
            if cur == target {
                return true;
            }
            if seen.insert(cur)
                && let Some(next) = self.deps.get(&cur)
            {
                stack.extend(next.iter().copied());
            }
        }
        false
    }
}

fn pat_value(model: &Modelled, pat: PatRef<'_>) -> Option<EvalValue> {
    let scale = |val, neg, unit| {
        let mut r = Rational::try_from(val).ok()?;
        if neg {
            r = r.checked_neg().ok()?;
        }
        if let Some(u) = unit {
            r = r
                .checked_mul(model.signed().shapes().unit_scale(u)?.ok()?)
                .ok()?;
        }
        Some(ValueOf::Num(r))
    };
    let seq = |ps: &[PatRef<'_>]| {
        ps.iter()
            .map(|&p| pat_value(model, p))
            .collect::<Option<Vec<_>>>()
    };
    match pat.form() {
        Pat::Any(ps) if ps.len() == 1 => pat_value(model, ps[0]),
        Pat::Test(Test::Number(n, None), _) => scale(n.value, n.negative, n.unit),
        Pat::Test(Test::List(ps, None), _) => Some(EvalValue::List(seq(&ps)?.into())),
        Pat::Test(Test::Tuple(ps), _) => Some(EvalValue::Tuple(seq(&ps)?.into())),
        Pat::Test(Test::Written(w), _) => match w {
            Written::Truth(b) => Some(EvalValue::Truth(b)),
            Written::Text(t) => Some(EvalValue::Text(t)),
            Written::None => Some(EvalValue::None),
            Written::EmptyMap => Some(EvalValue::Map(BTreeMap::new())),
            Written::Name(sym) => Some(EvalValue::Node(Holder::Decl(sym))),
            Written::Number(n) => scale(n.value, false, n.unit),
            _ => None,
        },
        _ => None,
    }
}
