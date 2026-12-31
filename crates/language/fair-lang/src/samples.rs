//! Calls a reader of a design's questions is held to: each function given
//! values of its parameters' types, with what evaluation gives of it.

use std::collections::BTreeMap;

use fair_core::Recorder;
use fair_core::question::Questions;
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Rational;
use fair_names::symbols::{Callable, FieldId, Group as _};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_syntax::NodeRef;
use fair_terms::ReadBy;
use fair_types::kind::{Base, TyForm, TyId, kinds};
use fair_types::num::NumBase;
use fair_value::{EvalValue, ValueOf};

/// The most values of one type kept to be given again, so that two arguments
/// are often equal and a key is often one a map holds.
const KEPT: usize = 24;

/// How deep a value is built before each part is its least.
const DEEP: usize = 5;

/// How many values are tried for one that is all that its type says.
const TRIED: usize = 8;

/// The texts a value is made of: marks the language and the texts of designs
/// read, so a function that reads a text takes more than one of its cases.
const TEXTS: [&str; 18] = [
    "", "a", "b", "ab", "a/b", "a/b.rs", "/a", ".", "..", "a.b", " a ", "a b", "a\nb\n", "\n",
    "12", "-3", "1.5", "#",
];

/// A repeatable run of choices.
struct Choices(u64);

impl Choices {
    /// One of `count` choices.
    fn of(&mut self, count: usize) -> usize {
        // A linear step and a mix of its high bits.
        self.0 = (self.0)
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let mixed = (self.0 >> 33) ^ (self.0 >> 17);
        usize::try_from(mixed).unwrap_or(0) % count.max(1)
    }
}

struct Making<'m> {
    model: &'m Modelled,
    eval: Eval<'m>,
    /// The function that the values made are given to.
    at: Option<NodeRef>,
    choices: Choices,
    kept: BTreeMap<TyId, Vec<EvalValue>>,
}

impl Making<'_> {
    fn keep(&mut self, ty: TyId, value: &EvalValue) {
        let ty = self.model.signed().types().unrefined(ty);
        let at = self.choices.of(KEPT);
        let kept = self.kept.entry(ty).or_default();
        if let Some(slot) = kept.get_mut(at) {
            *slot = value.clone();
        } else if !kept.contains(value) {
            kept.push(value.clone());
        }
    }

    /// A value of `ty`; none of a type whose values only a run makes, or
    /// where what the type says holds of none that was tried.
    fn value(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        let at = self.at?;
        for _ in 0..TRIED {
            let made = self.unasked(ty, depth)?;
            if self.eval.is_of(made.clone(), at, ty) == Ok(true) {
                return Some(made);
            }
        }
        None
    }

    /// A value of the type under the refinements of `ty`, each part one of its type.
    fn unasked(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        let bare = self.model.signed().types().unrefined(ty);
        let had = self.kept.get(&bare).map_or(0, Vec::len);
        if had > 0 && self.choices.of(2) == 0 {
            let at = self.choices.of(had);
            return self.kept.get(&bare)?.get(at).cloned();
        }
        let made = self.fresh(bare, depth)?;
        self.keep(bare, &made);
        Some(made)
    }

    fn fields(
        &mut self,
        holder: TyId,
        fields: Vec<FieldId>,
        depth: usize,
    ) -> Option<Vec<(FieldId, EvalValue)>> {
        let mut made = Vec::with_capacity(fields.len());
        for field in fields {
            let ty = self.model.signed().field_ty(holder, field)?;
            made.push((field, self.value(ty, depth + 1)?));
        }
        Some(made)
    }

    fn many(&mut self, ty: TyId, depth: usize) -> Option<Vec<EvalValue>> {
        let count = if depth >= DEEP { 0 } else { self.choices.of(4) };
        (0..count).map(|_| self.value(ty, depth + 1)).collect()
    }

    fn fresh(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        let model = self.model;
        let signed = model.signed();
        let (symbols, layouts) = (signed.names().symbols(), signed.names().layouts());
        if depth > DEEP * 3 {
            return None;
        }
        let int = |choices: &mut Choices| {
            let n = i128::try_from(choices.of(7)).unwrap_or(0) - 2;
            Rational::from(n)
        };
        Some(match signed.types().kind(ty) {
            TyForm::Base(kinds::BaseOf(base)) => match base {
                Base::Bool => EvalValue::Truth(self.choices.of(2) == 0),
                Base::Num(NumBase::Int) => EvalValue::Num(int(&mut self.choices)),
                Base::Num(_) => {
                    let by = Rational::from(i128::try_from(self.choices.of(3)).ok()? + 1);
                    EvalValue::Num(int(&mut self.choices).checked_div(by).ok()?)
                }
                Base::Chars(_) => EvalValue::Text(Box::from(TEXTS[self.choices.of(TEXTS.len())])),
            },
            TyForm::Quantity(_) | TyForm::Param(_) => EvalValue::Num(int(&mut self.choices)),
            TyForm::None(_) => EvalValue::None,
            TyForm::Optional(kinds::Optional(of)) => {
                if depth >= DEEP || self.choices.of(3) == 0 {
                    EvalValue::None
                } else {
                    self.value(*of, depth + 1)?
                }
            }
            TyForm::Record(form) => {
                let fields = layouts.fields_of(form.of)?.ok()?.collect();
                let fields = self.fields(ty, fields, depth)?;
                ValueOf::record(form.of, layouts, fields).ok()?
            }
            TyForm::Enum(form) => {
                let held: Vec<_> = match &form.held {
                    fair_types::kind::EnumHeld::All => symbols.variants(form.of).to_vec(),
                    fair_types::kind::EnumHeld::Only(some) => some.to_vec(),
                };
                let plain: Vec<_> = (held.iter().copied())
                    .filter(|one| !layouts.carries(*one))
                    .collect();
                let from = if depth >= DEEP && !plain.is_empty() {
                    plain
                } else {
                    held
                };
                let of = *from.get(self.choices.of(from.len()))?;
                let fields = layouts.payload_fields(of)?.ok()?.collect();
                let fields = self.fields(ty, fields, depth)?;
                ValueOf::variant(of, layouts, fields).ok()?
            }
            TyForm::Arm(kinds::ArmOf(of)) => {
                let fields = layouts.payload_fields(*of)?.ok()?.collect();
                let fields = self.fields(ty, fields, depth)?;
                ValueOf::variant(*of, layouts, fields).ok()?
            }
            TyForm::Listed(form) => {
                let items = self.many(form.of, depth)?;
                match form.kind {
                    fair_syntax::CollectionKind::List => EvalValue::List(items.into()),
                    fair_syntax::CollectionKind::Set => EvalValue::Set(items.into_iter().collect()),
                }
            }
            TyForm::Map(form) => {
                let mut pairs = BTreeMap::new();
                for key in self.many(form.key, depth)? {
                    pairs.insert(key, self.value(form.value, depth + 1)?);
                }
                EvalValue::Map(pairs)
            }
            TyForm::Tuple(kinds::Tuple(items)) => {
                let items = items.iter().map(|one| self.value(*one, depth + 1));
                EvalValue::Tuple(items.collect::<Option<_>>()?)
            }
            TyForm::Sum(kinds::Sum(arms)) => {
                let at = self.choices.of(arms.len());
                self.value(*arms.get(at)?, depth + 1)?
            }
            TyForm::Opaque(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => return None,
        })
    }
}

/// That each function of the design `within` interprets, and of std's where
/// `with_std`, gives what evaluation gives of it at some values of the types
/// it takes, `each` calls at most of one function.
pub(crate) fn questions(within: &Interpreted, with_std: bool, each: usize) -> Questions {
    let model = within.model();
    let symbols = model.signed().names().symbols();
    let sigs = model.signed().sigs();
    let mut making = Making {
        model,
        eval: Eval::over(within),
        at: None,
        choices: Choices(7),
        kept: BTreeMap::new(),
    };
    let fns = model.every::<kind::Fn>().map(|one| Callable::Fn(one.id()));
    let methods = (model.every::<kind::Method>()).map(|one| Callable::Method(one.id()));
    let answers = (model.every::<kind::Answer>()).map(|one| Callable::Answer(one.id()));
    let every: Vec<Callable> = fns.chain(methods).chain(answers).collect();
    let mut made: Vec<Vec<(Vec<EvalValue>, EvalValue)>> = vec![Vec::new(); every.len()];
    // What one function gives is what another takes, so each is run again
    // once every other has run.
    for _ in 0..3 {
        for (of, calls) in every.iter().zip(&mut made) {
            if !with_std && !symbols.is_design(of.symbol()) {
                continue;
            }
            let opened = model.bodies().sound(*of);
            let Ok(sig) = ReadBy::from(*of).callee().sig(sigs) else {
                continue;
            };
            let Some(gives) = sig.gives().or_else(|| model.signed().types().truth_ty()) else {
                continue;
            };
            // A function std gives no body, which the evaluator computes, is
            // read by its line.
            let at = (opened.as_ref()).map_or_else(
                || symbols.node(of.symbol()),
                |opened| Some(opened.root().at()),
            );
            let takes: Vec<TyId> = opened.map_or_else(
                || sig.takes(sigs),
                |opened| opened.params().iter().map(|one| one.ty()).collect(),
            );
            let Some(at) = at else {
                continue;
            };
            making.at = Some(at);
            for _ in 0..each {
                let args = takes.iter().map(|ty| making.value(*ty, 0));
                let Some(args) = args.collect::<Option<Vec<EvalValue>>>() else {
                    continue;
                };
                let mut eval = Eval::over(within);
                let Ok(gave) = eval.call_callable(*of, &args, at) else {
                    continue;
                };
                making.keep(gives, gave.raw());
                let call = (args, gave.raw().clone());
                if calls.len() < each && !calls.contains(&call) {
                    calls.push(call);
                }
            }
        }
    }
    let mut recorder = Recorder::over(within);
    for (of, calls) in every.iter().zip(&made) {
        if !calls.is_empty() {
            recorder.calls(*of, calls);
        }
    }
    recorder.recorded()
}
