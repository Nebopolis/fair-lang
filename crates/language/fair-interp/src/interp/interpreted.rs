//! A model with std's natives and, for a design, its deliverables and the
//! law table: the door to interpreting it. Every evaluation and every
//! session is opened over one.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::eval::{Eval, WaitError};
use crate::library::{Delivered, Evaluating, Folders, NativeCall, Natives};
use crate::range::RangeValue;
use fair_names::marks::Given;
use fair_names::standard::StdError;
use fair_names::symbols::{Callable, ConstId, Group as _, Holder, RecordId, RuleId, Sym, ValueId};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::value::{ModelNoValue, ModelPartial};
use fair_sema::model::{Modelled, StdModel, WaitSets};
use fair_sema::std_items::WaitMark;
use fair_sema::std_items::role::CoreNative;
use fair_terms::{Callee, ReadBy};
use fair_types::asks::{Again, Ask, Said, Tested};
use fair_types::kind::TyId;
use fair_value::{CheckerFault, EvalValue, Evaluated, NoValue};

use super::forms::law_plan;
use super::handles::AtTypes;
use super::laws::{Apart, Beside, LawTable, Linked};
use super::picks::{Picks, PicksOf};
use fair_types::kind::TyForm;

use super::readback::{OpenValues, Pin};
use super::session::Asker;
use super::suits::{first_least, tries};

/// A model with std's natives and, for a design, its deliverables: the door
/// to interpreting it.
#[derive(Debug)]
pub struct Interpreted {
    model: Arc<Modelled>,
    natives: Arc<dyn BoundNatives>,
    delivered: Option<Arc<dyn Delivered>>,
    /// The model's law table, built on the first ask and shared
    /// by `design` with `bare`.
    laws: Arc<OnceLock<LawTable>>,
    /// The declared values of every record, evaluated in this
    /// interpretation: the map built on the first ask, each record's values
    /// on the first ask for that record. `design` starts it empty.
    ranges: OnceLock<BTreeMap<RecordId, OnceLock<Box<[RangeValue]>>>>,
    /// What each computation made once in this interpretation found. One that came past the
    /// frames it had room for is kept with that room, since with more it finds more.
    computed: Mutex<HashMap<(Once, Option<usize>), Computed>>,
    /// The picks of each field of each known collection a binder read.
    picks: Mutex<HashMap<PicksOf, Arc<Picks>>>,
    /// The sample values of each type asked for so far.
    samples: Mutex<HashMap<TyId, Arc<[EvalValue]>>>,
    /// What each type asked about so far says of a value of it, up to each part that is
    /// tested, with those parts.
    said: Mutex<SaidOfTypes>,
    /// The refinements of each such type, each after those its condition rests on.
    in_turn: Mutex<HashMap<TyId, Arc<[Ask]>>>,
    /// Walks computed for each callable/op so far, keyed by symbol.
    walks: Mutex<CachedWalks>,
    /// What the design's wait functions answer of its events, ops, and effects,
    /// alongside any wait function failures.
    waits: OnceLock<(WaitSets, Vec<WaitError>)>,
}

type CachedWalks = HashMap<Sym, Result<BTreeSet<Vec<Sym>>, NoValue>>;

/// What a type says of a value of it, with the parts where that stops.
pub(super) type SaidUpTo = (Said, Vec<Again>);

/// What each type says of a value of it, up to each part that is tested.
type SaidOfTypes = HashMap<(TyId, Option<Tested>), Arc<SaidUpTo>>;

/// What one question was told of the functions whose promises may keep it from an answer:
/// of each, whether it answers for its own contract. No other question adds to it.
#[derive(Clone, Default, Debug)]
pub struct Told(Rc<BTreeMap<Sym, Apart>>);

impl Told {
    /// Whether it was told of `of`.
    #[must_use]
    pub fn has(&self, of: Sym) -> bool {
        self.0.contains_key(&of)
    }

    /// Whether it was told that `of` answers for its own contract.
    #[must_use]
    pub fn is_apart(&self, of: Sym) -> bool {
        self.of(of) == Some(Apart::Yes)
    }

    /// What it was told of `of`.
    pub(super) fn of(&self, of: Sym) -> Option<Apart> {
        self.0.get(&of).copied()
    }
}

/// A value known whole, with its type and the declaration it came from.
pub(super) type KnownAs = (EvalValue, TyId, Option<Sym>);

/// A const or a declared value, which a session reads once and keeps.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) enum Kept {
    Const(ConstId),
    Declared(ValueId),
}

/// What an interpretation computes once for every session over it.
#[derive(PartialEq, Eq, Hash, Debug)]
pub(super) enum Once {
    /// A call of a declarative function or op at arguments each known whole.
    Call(Callable, Box<[KnownAs]>),
    Kept(Kept),
}

/// What a computation found in an evaluation of its own: its value, where
/// it knows one whole, the bodies of binders and of calls its own terms
/// read, and each const and declared value it read at any depth, with the
/// bodies that one's own terms read.
#[derive(Clone, Debug)]
pub(super) struct Computed {
    pub(super) known: Option<KnownAs>,
    /// How many frames it opened over those of what read it, at most.
    pub(super) frames: usize,
    pub(super) bodies: usize,
    pub(super) kept: Box<[(Kept, usize)]>,
}

impl Interpreted {
    /// Std's model with its natives, which find the roles they read on it
    /// once, and the function each word they claim names.
    ///
    /// # Errors
    /// Std lacks a function the natives compute or a role they read.
    pub fn std<N: Natives>(
        std: &StdModel<N::Computes>,
        natives: N,
    ) -> Result<Interpreted, StdError> {
        let model = Arc::clone(std.model());
        let given = model.signed().names().given::<N::Computes>()?;
        let reads = natives.reads(std)?;
        Ok(Interpreted {
            model,
            natives: Arc::new(LoadedNatives {
                natives,
                reads,
                given,
            }),
            delivered: None,
            laws: Arc::new(OnceLock::new()),
            ranges: OnceLock::new(),
            computed: Mutex::default(),
            picks: Mutex::default(),
            samples: Mutex::default(),
            said: Mutex::default(),
            in_turn: Mutex::default(),
            walks: Mutex::default(),
            waits: OnceLock::new(),
        })
    }

    /// A design's model over `std`, before its deliverables are known: a
    /// native that reads them gives none.
    #[must_use]
    pub fn bare(model: Modelled, std: &Interpreted) -> Interpreted {
        Interpreted {
            model: Arc::new(model),
            natives: Arc::clone(&std.natives),
            delivered: None,
            laws: Arc::new(OnceLock::new()),
            ranges: OnceLock::new(),
            computed: Mutex::default(),
            picks: Mutex::default(),
            samples: Mutex::default(),
            said: Mutex::default(),
            in_turn: Mutex::default(),
            walks: Mutex::default(),
            waits: OnceLock::new(),
        }
    }

    /// The same design once its deliverables are known: it shares `bare`'s
    /// model, natives and law table, and adds the deliverables. `bare` stays
    /// usable.
    #[must_use]
    pub fn design(bare: &Interpreted, delivered: Arc<dyn Delivered>) -> Interpreted {
        Interpreted {
            model: Arc::clone(&bare.model),
            natives: Arc::clone(&bare.natives),
            delivered: Some(delivered),
            laws: Arc::clone(&bare.laws),
            ranges: OnceLock::new(),
            computed: Mutex::default(),
            picks: Mutex::default(),
            samples: Mutex::default(),
            said: Mutex::default(),
            in_turn: Mutex::default(),
            walks: Mutex::default(),
            waits: OnceLock::new(),
        }
    }

    /// Walks of `sym` computed once in this interpretation.
    pub(crate) fn walks_cached(
        &self,
        sym: Sym,
        compute: impl FnOnce() -> Result<BTreeSet<Vec<Sym>>, NoValue>,
    ) -> Result<BTreeSet<Vec<Sym>>, NoValue> {
        let kept = || (self.walks.lock()).unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = kept().get(&sym) {
            return found.clone();
        }
        let result = compute();
        kept().insert(sym, result.clone());
        result
    }

    /// A few values of `ty` that meet all it asks of one, made once: none where
    /// evaluation finds none.
    pub(super) fn samples(&self, ty: TyId) -> Arc<[EvalValue]> {
        let kept = || (self.samples.lock()).unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(&ty) {
            return Arc::clone(known);
        }
        let made: Arc<[EvalValue]> = super::case::samples(self, ty).into();
        kept().insert(ty, Arc::clone(&made));
        made
    }

    /// What `ty` says of each value of it, worked out once: all of it, or what it says up to
    /// each part that `tested` takes, with those parts.
    pub(super) fn said_of(&self, ty: TyId, tested: Option<Tested>) -> Arc<SaidUpTo> {
        let kept = || (self.said.lock()).unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(&(ty, tested)) {
            return Arc::clone(known);
        }
        let signed = self.model.signed();
        let made = Arc::new(match tested {
            Some(tested) => signed.said_up_to(ty, tested),
            None => (signed.said_of(ty), Vec::new()),
        });
        kept().insert((ty, tested), Arc::clone(&made));
        made
    }

    /// Every refinement `ty` asks of a value, each after those that its own condition rests
    /// on, worked out once.
    pub(super) fn asks_in_turn(&self, ty: TyId) -> Arc<[Ask]> {
        let kept = || (self.in_turn.lock()).unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(&ty) {
            return Arc::clone(known);
        }
        let made: Arc<[Ask]> = self.model.signed().asks_in_turn(ty).into();
        kept().insert(ty, Arc::clone(&made));
        made
    }

    /// The model it interprets.
    #[must_use]
    pub fn model(&self) -> &Arc<Modelled> {
        &self.model
    }

    /// Whether `model` is the model this interpretation interprets.
    pub(crate) fn owns(&self, model: &Modelled) -> bool {
        self.model.is(model)
    }

    #[cfg(test)]
    pub(crate) fn for_test(model: Arc<Modelled>) -> Interpreted {
        #[derive(Debug)]
        struct NoNatives;

        impl BoundNatives for NoNatives {
            fn call(
                &self,
                _: Declared<'_, kind::Fn>,
                _: NativeCall<'_>,
                _: &mut dyn Evaluating,
            ) -> Evaluated {
                Err(NoValue::Fault(CheckerFault::UnboundEnv))
            }

            fn call_core(
                &self,
                _: CoreNative,
                _: NativeCall<'_>,
                _: &mut dyn Evaluating,
            ) -> Evaluated {
                Err(NoValue::Fault(CheckerFault::UnboundEnv))
            }
        }

        Interpreted {
            model,
            natives: Arc::new(NoNatives),
            delivered: None,
            laws: Arc::new(OnceLock::new()),
            ranges: OnceLock::new(),
            computed: Mutex::default(),
            picks: Mutex::default(),
            samples: Mutex::default(),
            walks: Mutex::default(),
            said: Mutex::default(),
            in_turn: Mutex::default(),
            waits: OnceLock::new(),
        }
    }

    /// What the design's wait functions answer of its events, ops, and effects, computed once.
    #[must_use]
    pub fn waits(&self) -> &WaitSets {
        &self.waits_computed().0
    }

    /// Wait functions that did not compute for an op, effect, or event of the design.
    #[must_use]
    pub fn wait_errors(&self) -> &[WaitError] {
        &self.waits_computed().1
    }

    fn waits_computed(&self) -> &(WaitSets, Vec<WaitError>) {
        self.waits.get_or_init(|| {
            let model = self.model();
            let mut eval = Eval::over(self);
            let mut sets = WaitSets::default();
            let mut errors = Vec::new();
            for v in model.every::<kind::Variant>() {
                let sym = v.sym();
                let args = [EvalValue::Node(Holder::Decl(sym))];
                match eval.min_wait(WaitMark::ComesWithin, sym, &args, v.at()) {
                    Ok(Some(_)) => {
                        sets.timed.insert(v.id());
                    }
                    Ok(None) => {}
                    Err(err) => errors.push(err),
                }
            }
            let mut check = |mark, sym, at, target: &mut BTreeSet<Sym>| {
                let args = [EvalValue::Node(Holder::Decl(sym))];
                match eval.any_wait(mark, sym, &args, at) {
                    Ok(true) => {
                        target.insert(sym);
                    }
                    Ok(false) => {}
                    Err(err) => errors.push(err),
                }
            };
            for op in model.every::<kind::Op>() {
                check(WaitMark::NotWaited, op.sym(), op.at(), &mut sets.not_waited);
            }
            for ef in model.every::<kind::Effect>() {
                check(WaitMark::NotWaited, ef.sym(), ef.at(), &mut sets.not_waited);
                check(
                    WaitMark::WaitsOutside,
                    ef.sym(),
                    ef.at(),
                    &mut sets.waits_outside,
                );
            }
            (sets, errors)
        })
    }

    /// The design's folders as an evaluation reads them, or none for std's.
    #[must_use]
    pub fn folders(&self) -> Option<Folders<'_>> {
        let files = self.model.signed().names();
        files.is_design().then_some(Folders { files })
    }

    /// Each function or definition no body gives that promises something of what `of`,
    /// another, gives.
    pub fn promising(
        &self,
        of: Sym,
    ) -> impl Iterator<Item = Declared<'_, kind::CallableDecl>> + use<'_> {
        self.laws().promising(of).map(|by| self.model.handle(by))
    }

    /// The other rules, and the functions, that state something of what the
    /// design's rule `rule` states something of, or of what one of them does.
    #[must_use]
    pub fn stated_beside(&self, rule: RuleId) -> Vec<Sym> {
        let laws = self.laws();
        let symbols = self.model.signed().names().symbols();
        let linked = laws
            .linked(
                laws.stated_of(rule),
                Beside::rule(Some(rule), Asker::Everything),
                symbols,
            )
            .unwrap_or_default();
        let mut beside: Vec<Sym> = linked.into_iter().map(Linked::symbol).collect();
        for of in laws.stated_of(rule) {
            let own = Callable::of(*of).map(ReadBy::from);
            if own.is_some_and(|own| self.model.promised(own).next().is_some())
                && !beside.contains(of)
            {
                beside.push(*of);
            }
        }
        beside
    }

    /// The functions that promise something of their own calls, of those that state something
    /// of what the design's rule `rule` states something of, or of what one of them does.
    pub fn of_themselves_beside<'m>(
        &'m self,
        rule: Declared<'m, kind::Rule>,
    ) -> impl Iterator<Item = Declared<'m, kind::CallableDecl>> {
        let laws = self.laws();
        let symbols = self.model.signed().names().symbols();
        let of_themselves =
            laws.of_themselves(laws.stated_of(rule.id()), Asker::Everything, symbols);
        of_themselves.map(|by| self.model.handle(by))
    }

    /// What each call of the functions and ops no body gives that `rule`
    /// states something of may give, most likely first: one of a few values
    /// made of what is stated of it, where the design's rules do not define it.
    #[must_use]
    pub fn tried_for(&self, rule: Declared<'_, kind::Rule>) -> Vec<OpenValues> {
        let laws = self.laws();
        let defined = self.defined_by(rule).unwrap_or_default();
        let of: Vec<_> = (laws.stated_of(rule.id()).iter())
            .filter_map(|of| {
                let by = ReadBy::from(Callable::of(*of)?);
                let known = tries(&self.model, by, laws.stating(std::slice::from_ref(of)));
                Some((by, known))
            })
            .collect();
        let most = of.iter().map(|(_, known)| *known).max().unwrap_or_default();
        let tried = (0..most).map(|nth| {
            let mut each = defined.clone();
            each.0
                .extend((of.iter()).map(|(by, _)| (AtTypes::any(*by), Pin::Tried(nth))));
            each
        });
        tried.collect()
    }

    /// What the design's rules define of the functions and ops no body gives
    /// that `rule` states something of, its own equations first. None where
    /// no equation of theirs defines one.
    #[must_use]
    pub fn defined_by(&self, rule: Declared<'_, kind::Rule>) -> Option<OpenValues> {
        let laws = self.laws();
        let of = laws.stated_of(rule.id());
        let others = (laws.stating(of)).filter(|other| *other != rule.id());
        let equations = std::iter::once(rule.id()).chain(others).flat_map(|by| {
            let contract = self.model.handle::<kind::Rule>(by).given_law();
            let defines = contract.map(|law| law_plan(law).defines(&self.model));
            let defines = defines.unwrap_or_default().into_iter().enumerate();
            defines.map(move |(nth, one)| (AtTypes::any(one.of), Pin::Law(by, nth)))
        });
        let equations = equations.filter(|(by, _)| of.contains(&by.of.symbol()));
        let equations: Vec<_> = equations.collect();
        (!equations.is_empty()).then_some(OpenValues(equations))
    }

    /// The design's rule `rule`, then each other that states something of what those
    /// before it do.
    #[must_use]
    pub fn facts_with(&self, rule: Declared<'_, kind::Rule>) -> Vec<Declared<'_, kind::Rule>> {
        let laws = self.laws();
        let mut facts = vec![rule.id()];
        let mut nth = 0;
        while let Some(fact) = facts.get(nth).copied() {
            for other in laws.stating(laws.stated_of(fact)) {
                if !facts.contains(&other) {
                    facts.push(other);
                }
            }
            nth += 1;
        }
        facts
            .into_iter()
            .map(|fact| self.model.handle(fact))
            .collect()
    }

    /// The design's rules that state something of what `gave` holds to a value, and of what
    /// those do in turn. None where one reads a function of `unsaid`, whose contract would
    /// show it, and where the contract of another that `gave` holds to nothing states
    /// something of those too, and the question was not `told` that it is met whatever they
    /// give.
    pub(super) fn facts_of(
        &self,
        gave: &OpenValues,
        unsaid: &BTreeSet<Sym>,
        told: &Told,
        asker: Asker,
    ) -> Option<Vec<Declared<'_, kind::Rule>>> {
        let of: Vec<Sym> = gave.0.iter().map(|(by, _)| by.of.symbol()).collect();
        let is_apart = |by| told.is_apart(by);
        let symbols = self.model.signed().names().symbols();
        let beside = Beside {
            but: None,
            unsaid,
            is_apart: &is_apart,
            asker,
        };
        let linked = self.laws().linked(&of, beside, symbols)?;
        let reads_unsaid =
            |rule| (self.laws().stated_of(rule).iter()).any(|by| unsaid.contains(by));
        let mut facts = Vec::with_capacity(linked.len());
        for one in linked {
            match one {
                Linked::Law(law) if !reads_unsaid(law.rule) => {
                    facts.push(self.model.handle(law.rule));
                }
                Linked::Promise(by) if of.contains(&by.of.symbol()) => {}
                Linked::Law(_) | Linked::Promise(_) => return None,
            }
        }
        Some(facts)
    }

    /// What a search for values under which `facts` hold starts from, most likely first:
    /// one answer for each function they state something of that says whether something
    /// holds, and no value or an empty collection for each that may give one. What
    /// it holds to nothing is left to the search.
    #[must_use]
    pub fn seeds(&self, facts: &[Declared<'_, kind::Rule>]) -> Vec<OpenValues> {
        let laws = self.laws();
        let signed = self.model.signed();
        let (types, sigs) = (signed.types(), signed.sigs());
        let mut truths: Vec<(ReadBy, bool)> = Vec::new();
        let mut empty: Vec<(AtTypes<ReadBy>, Pin)> = Vec::new();
        for of in facts.iter().flat_map(|fact| laws.stated_of(fact.id())) {
            let Some(callable) = Callable::of(*of) else {
                continue;
            };
            let Ok(sig) = Callee::from(callable).sig(sigs) else {
                continue;
            };
            let by = ReadBy::from(callable);
            let gives = sig.gives().map(|ty| types.unrefined(ty));
            if gives.is_none_or(|ty| Some(ty) == types.truth_ty()) {
                truths.push((by, self.is_in_a_round(self.model.handle(callable))));
            } else if gives.is_some_and(|ty| {
                matches!(
                    types.kind(ty),
                    TyForm::Optional(_) | TyForm::Listed(_) | TyForm::Map(_)
                )
            }) {
                let least = first_least(&self.model, by, laws.stating(std::slice::from_ref(of)));
                empty.push((AtTypes::any(by), Pin::Tried(least)));
            }
        }
        let starts = [
            (Some(true), true),
            (Some(false), true),
            (None, true),
            (Some(true), false),
            (Some(false), false),
            (None, false),
        ];
        let start = |(answer, is_empty): (Option<bool>, bool)| {
            let mut each = OpenValues::default();
            // What its contract allows is no answer where that turns on what it gives.
            let held = |answer, is_in_a_round| {
                if is_in_a_round {
                    Pin::Value(EvalValue::Truth(answer))
                } else {
                    Pin::Allowed(answer)
                }
            };
            let answers = answer.into_iter().flat_map(|answer| {
                (truths.iter()).map(move |(by, is_in_a_round)| {
                    (AtTypes::any(*by), held(answer, *is_in_a_round))
                })
            });
            each.complete(OpenValues(answers.collect()));
            if is_empty {
                each.complete(OpenValues(empty.clone()));
            }
            each
        };
        starts.into_iter().map(start).collect()
    }

    /// The other rules that state something of the functions and ops no body
    /// gives that the design's rule `rule` states something of.
    #[must_use]
    pub fn rules_beside(&self, rule: Declared<'_, kind::Rule>) -> Vec<Declared<'_, kind::Rule>> {
        let laws = self.laws();
        let beside = laws.stating(laws.stated_of(rule.id()));
        let beside = beside.filter(|other| *other != rule.id());
        beside.map(|other| self.model.handle(other)).collect()
    }

    /// Tells `told` whether the contract of `of` leaves what it reads free, and the same of
    /// each function that this turns on: `meets` says whether some value always meets the
    /// contract of a function, and `shows` whether bodies and contracts show a rule. Where
    /// it does, no session that is told so waits on what `of` promises.
    pub fn tells<'m>(
        &'m self,
        told: &mut Told,
        of: Declared<'m, kind::CallableDecl>,
        meets: &dyn Fn(Declared<'m, kind::CallableDecl>) -> bool,
        shows: &dyn Fn(Declared<'m, kind::Rule>) -> bool,
    ) {
        let mut asks = |of: Sym| match (Callable::of(of), RuleId::of(of)) {
            (Some(of), _) => meets(self.model.handle(of)),
            (None, Some(rule)) => shows(self.model.handle(rule)),
            (None, None) => false,
        };
        (self.laws()).apart(of.id(), Rc::make_mut(&mut told.0), &mut asks);
    }

    /// Whether what `of` promises turns on what `of` gives, by its own calls or by what the
    /// functions it reads promise.
    pub fn is_in_a_round(&self, of: Declared<'_, kind::CallableDecl>) -> bool {
        !self.laws().round_of(of.id()).is_empty()
    }

    /// The law table of its model, which every session over it reads.
    pub(crate) fn laws(&self) -> &LawTable {
        self.laws.get_or_init(|| LawTable::of(&self.model))
    }

    /// The deliverables, once known.
    pub(crate) fn delivered(&self) -> Option<&dyn Delivered> {
        self.delivered.as_deref()
    }

    /// Each value the design declares of `record`, as far as it computes, or
    /// why it has none, read once per record through this interpretation's
    /// range memo; empty where `record` is of another model.
    pub fn declared_values<'m>(
        &'m self,
        record: Declared<'m, kind::Record>,
    ) -> impl ExactSizeIterator<
        Item = (
            Declared<'m, Any>,
            Result<ModelPartial<'m>, ModelNoValue<'m>>,
        ),
    > + use<'m> {
        let model = record.owner();
        self.range_values(record).iter().map(move |entry| {
            let value = match &entry.value {
                Ok(part) => Ok(ModelPartial::new(model, part.clone())),
                Err(why) => Err(ModelNoValue::new(model, why.clone())),
            };
            (model.declaration(entry.sym), value)
        })
    }

    /// The values the design declares of `record`, each evaluated here,
    /// made once per record for this interpretation; empty where `record`
    /// is of another model.
    pub(crate) fn range_values(&self, record: Declared<'_, kind::Record>) -> &[RangeValue] {
        if !self.owns(record.owner()) {
            return &[];
        }
        let records = self.ranges.get_or_init(|| {
            (self.model.every::<kind::Record>())
                .map(|record| (record.id(), OnceLock::new()))
                .collect()
        });
        let values = records.get(&record.id()).map(|slot| {
            slot.get_or_init(|| {
                let mut each: Vec<RangeValue> = Eval::over(self)
                    .declared(record)
                    .into_iter()
                    .map(|(declared, value)| RangeValue {
                        sym: declared.sym(),
                        at: declared.at(),
                        value: value
                            .map(fair_sema::model::value::ModelPartial::into_raw)
                            .map_err(fair_sema::model::value::ModelNoValue::into_raw),
                    })
                    .collect();
                each.sort_by_key(|value| value.at);
                each.into_boxed_slice()
            })
        });
        values.map_or(&[][..], |values| &values[..])
    }

    /// What `once` computes with room for `room` more frames, by `compute` the first time
    /// any session of this interpretation asks it so.
    pub(super) fn computed_once(
        &self,
        once: Once,
        room: usize,
        compute: impl FnOnce(&Once) -> Computed,
    ) -> Computed {
        let computed = || self.computed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut key = (once, None);
        if let Some(found) = computed().get(&key).filter(|found| found.frames <= room) {
            return found.clone();
        }
        key.1 = Some(room);
        if let Some(found) = computed().get(&key) {
            return found.clone();
        }
        // The lock is not held while computing, since the computation asks
        // what it reads of this map too.
        let found = compute(&key.0);
        if found.frames <= room {
            key.1 = None;
        }
        computed().entry(key).or_insert(found).clone()
    }

    /// The picks `of` names, made by `make` the first time any session of
    /// this interpretation asks them.
    pub(super) fn picks(&self, of: PicksOf, make: impl FnOnce(&PicksOf) -> Picks) -> Arc<Picks> {
        let picks = || self.picks.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = picks().get(&of) {
            return Arc::clone(found);
        }
        let fresh = Arc::new(make(&of));
        Arc::clone(picks().entry(of).or_insert(fresh))
    }

    /// The value of a call of the given function `function` at known
    /// arguments, which std's natives claim and compute.
    pub(crate) fn native(
        &self,
        function: Declared<'_, kind::Fn>,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        self.natives.call(function, call, eval)
    }

    /// The value of a call of the core function `native` at known arguments.
    pub(crate) fn core_native(
        &self,
        native: CoreNative,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        self.natives.call_core(native, call, eval)
    }
}

/// Std's natives with std's declarations of the roles they read, found once
/// when std is interpreted and shared by every design over it.
trait BoundNatives: Send + Sync + fmt::Debug {
    /// The value of a call of `function`, which sema marked as one std's
    /// natives claim and compute, found by role in `given`.
    fn call(
        &self,
        function: Declared<'_, kind::Fn>,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated;

    /// The value of a call of the core function `native`.
    fn call_core(
        &self,
        native: CoreNative,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated;
}

/// The natives `N` and the declarations of std they read, found once.
#[derive(Debug)]
struct LoadedNatives<N: Natives> {
    natives: N,
    reads: N::Reads,
    given: Given<N::Computes>,
}

impl<N: Natives> BoundNatives for LoadedNatives<N> {
    fn call(
        &self,
        function: Declared<'_, kind::Fn>,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        let Some(role) = self.given.role(function.id().symbol()) else {
            return Err(NoValue::Fault(CheckerFault::MissingFor(
                function.id().symbol(),
            )));
        };
        self.natives.call(role, function, &self.reads, call, eval)
    }

    fn call_core(
        &self,
        native: CoreNative,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        self.natives.call_core(native, &self.reads, call, eval)
    }
}
