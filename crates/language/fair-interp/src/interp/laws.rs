//! The laws std and the design state: each a function marked `via law`,
//! whose body holds for every value of its parameters. A law is used
//! through its triggers, the terms of its body whose operands are its
//! parameters alone, of a form a domain has no complete theory of: a
//! product, a quotient, an operation on sets, or a call. Each goal is
//! given each law once, at every sort of its type parameters. A law no
//! trigger set covers is one the domain's own theories decide, and is
//! never given. The table is read once of a model.

use std::cell::Cell;
use std::collections::BTreeSet;

use fair_syntax::NodeRef;

use fair_names::symbols::{
    AnswerId, Callable, FieldId, FnId, Generic, Group as _, Routine, RuleId, Sym, TypeParamId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::std_items::GivenFn;
pub(super) use fair_terms::LawHead as Head;
use fair_terms::{Callee, ReadBy, TermRef};
use fair_types::kind::TyId;

use super::handles::{CallAt, Calling, CallingOf, Given, GivenOf, OpaqueOf, Why};
use super::machine::opened_body;
use super::session::{
    BoundLocals, Interpreting, Keeps, LocalBound, Meant, Opens, Standing, Trusted, TypeIs,
};
use super::sorts::SortsBy;
use super::theory::{Theory, World};

/// A term of a law's body: its head, and for each operand the place of
/// the parameter it is among the law's parameters.
#[derive(Clone, Debug)]
pub(super) struct Trigger {
    pub(super) head: Head,
    pub(super) params: Box<[usize]>,
}

/// One law, with each set of triggers that together bind each of its
/// parameters: every term of its body that binds them all alone, or else
/// one set of terms that covers them.
#[derive(Clone, Debug)]
pub(super) struct Law {
    pub(super) of: FnId,
    /// Whether the design states it, not std.
    design: bool,
    pub(super) covers: Box<[Box<[Trigger]>]>,
}

/// A rule the design states of an op with no body, read as a law over the
/// variables its leading `∀` binds, with the sets of its calls that read
/// such an op that a goal must meet for it to be given.
#[derive(Clone, Debug)]
pub(super) struct StatedLaw {
    pub(super) rule: RuleId,
    pub(super) covers: Box<[Box<[Trigger]>]>,
}

/// Each set of triggers that together bind each of `count` variables:
/// every trigger that binds them all alone, or else one set that covers
/// them. None where no set covers them.
fn covers(found: Vec<(Head, Box<[usize]>)>, count: usize) -> Option<Box<[Box<[Trigger]>]>> {
    let mut alone: Vec<Box<[Trigger]>> = Vec::new();
    let mut triggers: Vec<Trigger> = Vec::new();
    let mut covered = vec![false; count];
    for (head, places) in found {
        let trigger = Trigger {
            head,
            params: places,
        };
        if (0..count).all(|at| trigger.params.contains(&at)) {
            alone.push(Box::new([trigger.clone()]));
        }
        // A trigger that binds nothing new adds only instances.
        if trigger
            .params
            .iter()
            .all(|at| covered.get(*at).copied().unwrap_or(true))
        {
            continue;
        }
        for at in &trigger.params {
            if let Some(one) = covered.get_mut(*at) {
                *one = true;
            }
        }
        triggers.push(trigger);
    }
    let length = |set: &[Trigger]| {
        matches!(
            set,
            [Trigger {
                head: Head::Computed(fair_terms::Op::Length),
                ..
            }]
        )
    };
    if alone.len() > 1 && alone.iter().any(|set| !length(set.as_ref())) {
        alone.retain(|set| !length(set.as_ref()));
    }
    if !alone.is_empty() {
        Some(alone.into())
    } else if !triggers.is_empty() && covered.iter().all(|one| *one) {
        Some(Box::new([triggers.into()]))
    } else {
        None
    }
}

/// Each rule of `layer` that states what an op with no body gives, as a
/// law. Its triggers are its calls that read such an op, so a goal is
/// given it only where it reads one: each that binds its variables, or,
/// where it has none, each call. One whose variables no set of such
/// triggers covers is no law.
fn stated(layer: &Modelled) -> Vec<StatedLaw> {
    let rules = layer.every::<kind::Rule>();
    let laws = rules.filter_map(|rule| {
        let contract = rule.stated_law()?;
        let plan = super::forms::law_plan(contract);
        let locals: Vec<_> = plan.vars.iter().map(|(local, ..)| *local).collect();
        let open = |head: &Head| matches!(head, Head::Call(of) if layer.reads_open(*of));
        let terms = || plan.guards.iter().chain([&plan.body]).copied();
        let covers = if locals.is_empty() {
            let calls = terms().flat_map(TermRef::calls);
            let heads = calls.filter_map(|call| Callable::of(call.callee.symbol()).map(Head::Call));
            let each = heads.filter(open).map(|head| -> Box<[Trigger]> {
                Box::new([Trigger {
                    head,
                    params: Box::default(),
                }])
            });
            Some(each.collect::<Box<[_]>>()).filter(|covers| !covers.is_empty())?
        } else {
            let found = (terms().flat_map(|term| term.law_triggers(&locals)))
                .filter(|(head, _)| open(head))
                .collect();
            covers(found, locals.len())?
        };
        Some(StatedLaw {
            rule: rule.id(),
            covers,
        })
    });
    laws.collect()
}

/// How a provider's values are put in the one sort of every interface
/// value: of the provider's type `from`, read as the interface type `to`.
/// One injection's values answer each op by one definition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Injection {
    pub(super) from: TyId,
    pub(super) to: TyId,
}

/// What the law that a call is a body is of, or a law std or the design
/// states by its function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Defined {
    /// A law std or the design states.
    Stated(FnId),
    /// A call of the function or the definition, read by its body.
    Call(Callable),
    /// A call of the definition's op on a value of the injection.
    Through(AnswerId, Injection),
    /// A rule the design states of an op with no body.
    Rule(RuleId),
}

impl Defined {
    /// The function or the definition whose body the law reads, none for
    /// a rule's.
    pub(super) const fn callable(self) -> Option<Callable> {
        match self {
            Defined::Stated(of) => Some(Callable::Fn(of)),
            Defined::Call(of) => Some(of),
            Defined::Through(answer, _) => Some(Callable::Answer(answer)),
            Defined::Rule(_) => None,
        }
    }

    /// The symbol of what states the law.
    pub(super) fn symbol(self) -> Sym {
        match self {
            Defined::Stated(of) => of.symbol(),
            Defined::Call(of) => of.symbol(),
            Defined::Through(answer, _) => answer.symbol(),
            Defined::Rule(rule) => rule.symbol(),
        }
    }

    /// Whether it is the law of a body, which a call reads.
    pub(super) const fn is_body(self) -> bool {
        match self {
            Defined::Stated(_) | Defined::Rule(_) => false,
            Defined::Call(_) | Defined::Through(..) => true,
        }
    }
}

/// What a model's laws are, read once.
#[derive(Debug)]
pub(crate) struct LawTable {
    /// The laws a goal's terms match.
    matched: Vec<Law>,
    /// The laws the design states as rules of ops with no body.
    stated: Vec<StatedLaw>,
    /// The laws of no parameters over a step, such as that time advances,
    /// which every step holds.
    steps: Vec<FnId>,
    /// Each function or definition with a body that reaches itself through
    /// calls: its calls are read by its body as a law of them.
    recursive: Vec<Callable>,
    /// Each callable (`fn`, inherent `op`, or `provides` answer) whose body,
    /// or one it calls, reads a place.
    reading: BTreeSet<Callable>,
    /// Each function whose value rests on the design's declarations alone.
    declarative: BTreeSet<FnId>,
    /// Each callable of the layer the world gives a value of: `via observed`.
    observed: Vec<Callable>,
    /// Each field no two elements of a collection of its record share:
    /// `via unique`.
    unique: Vec<FieldId>,
}

impl LawTable {
    /// The laws of `layer` and of std under it.
    pub(super) fn of(layer: &Modelled) -> LawTable {
        let observed: Vec<Callable> = layer.observed_callables().collect();
        let unique = layer.unique_fields().collect();
        let bodies = layer.bodies();
        let mut laws = Vec::new();
        let mut steps = Vec::new();
        for &of in layer.law_marked_fns() {
            let owner = of.symbol();
            let Some(callable) = bodies.sound(of) else {
                continue;
            };
            let locals = callable.params();
            // A law over a step, which no term of a goal matches, holds of every step.
            let stepped = !callable.root().reads_one_state();
            if locals.is_empty() && stepped {
                steps.push(of);
                continue;
            }
            // A law with no trigger, such as one over states, holds no
            // term a goal could match.
            let Some(covers) = covers(callable.root().law_triggers(&locals), locals.len()) else {
                continue;
            };
            laws.push(Law {
                of,
                design: layer.signed().names().symbols().is_design(owner),
                covers,
            });
        }
        let stated = stated(layer);
        let recursive = recursive(layer);
        let reading = reading(layer);
        let declarative = declarative(layer, &recursive, &reading, &observed);
        LawTable {
            matched: laws,
            stated,
            steps,
            recursive,
            reading,
            declarative,
            observed,
            unique,
        }
    }

    /// Whether `of`'s value at given arguments rests on the design's
    /// declarations alone, so one call at those arguments is every call's
    /// value, in every goal.
    pub(super) fn declarative(&self, of: FnId) -> bool {
        self.declarative.contains(&of)
    }

    /// Whether `of`'s value rests on a place it or a callable it calls
    /// reads, so two calls at one moment and arguments are one value and
    /// calls at two moments need not be.
    pub(super) fn reads_state(&self, of: Callable) -> bool {
        self.reading.contains(&of)
    }

    /// Whether `of` is read by its contracts rather than a body: an op, a
    /// definition with no body, a `via observed` callable, a given-arguments
    /// function, or one with a promised contract.
    pub(super) fn read_by_contract(&self, model: &Modelled, of: ReadBy) -> bool {
        of.fn_id().is_none_or(|of| {
            let given = model.vocab().given_fn(of);
            model.bodies().defines(of)
                || given
                    .is_some_and(|given| matches!(given, fair_sema::std_items::GivenFn::Arguments))
                || self.observed.contains(&Callable::Fn(of))
                || (model.promised(ReadBy::Fn(of))).any(|(_, kept)| kept.is_contract())
        })
    }

    /// Whether no two elements of a collection of `field`'s record share
    /// its value: it is `via unique`.
    pub(super) fn unique(&self, field: FieldId) -> bool {
        self.unique.contains(&field)
    }

    /// Whether `of` reaches itself through calls, so its calls are read by
    /// the law of its body.
    pub(super) fn recursive(&self, of: Callable) -> bool {
        self.recursive.contains(&of)
    }

    /// Whether `of` is marked `via observed`.
    pub(super) fn observed(&self, of: Callable) -> bool {
        self.observed.contains(&of)
    }

    /// The laws every step holds.
    pub(super) fn steps(&self) -> &[FnId] {
        &self.steps
    }

    /// Whether some law a goal trusting `std_alone` is given has a
    /// trigger of `head`.
    pub(super) fn wants(&self, head: Head, std_alone: bool) -> bool {
        let stated = (!std_alone).then_some(&self.stated).into_iter().flatten();
        let covers =
            (self.given(std_alone).map(|law| &law.covers)).chain(stated.map(|law| &law.covers));
        covers
            .flat_map(|covers| covers.iter())
            .any(|cover| cover.iter().any(|one| one.head == head))
    }

    /// Every law a goal is given: std's alone where `std_alone`.
    pub(super) fn given(&self, std_alone: bool) -> impl Iterator<Item = &Law> {
        (self.matched.iter()).filter(move |law| !(std_alone && law.design))
    }

    /// Every law the design states of an op with no body that a goal
    /// trusting `trusted` is given.
    pub(super) fn stated(&self, trusted: Trusted) -> impl Iterator<Item = &StatedLaw> {
        (self.stated.iter()).filter(move |law| trusted.gives_stated(law.rule))
    }
}

impl<'m, W: super::theory::World<'m>, Over: Standing<'m>>
    super::session::Interpreting<'m, W, Over>
{
    /// Gives the domain each law the goal may rest on, once and at every
    /// sort of its type parameters: each recursive function's or
    /// definition's body a call read asked for, then each law std or the
    /// design states that some cover of triggers the goal met, or that has
    /// a meaning, then the bodies those asked for. A law that has no
    /// meaning is a doubt only where the goal met each head of one of its
    /// covers.
    pub(super) fn laws_given(&mut self, w: &mut W) {
        let Some(std_only) = self.std_only() else {
            return;
        };
        self.laws_defined(w);
        let within = self.within;
        for law in within.laws().given(std_only) {
            let defined = Defined::Stated(law.of);
            if self.memo.laws.contains(&defined) {
                continue;
            }
            let met = law.covers.iter().any(|cover| {
                cover.iter().all(|trigger| {
                    self.layers()
                        .any(|layer| layer.seen.iter().any(|one| one.head == trigger.head))
                })
            });
            // `set_of_size` lowers `set_of(l)` to `SeqOp::Members(l)`, which
            // would otherwise match every `x ∈ l` and `∀ x ∈ l` and inject
            // `size(members(l))` into `Sets::sized` even when `set_of` is never used.
            let only_set_of = !law.covers.is_empty()
                && law.covers.iter().all(|cover| {
                    matches!(
                        cover.as_ref(),
                        [Trigger {
                            head: Head::Computed(fair_terms::Op::SetOf),
                            ..
                        }]
                    )
                });
            if only_set_of && !met {
                continue;
            }
            self.law_given(defined, Some(&law.covers), met, w);
        }
        if let Some(trusted) = self.trusted {
            for law in within.laws().stated(trusted) {
                let met = law.covers.iter().any(|cover| {
                    cover.iter().all(|trigger| {
                        self.layers()
                            .any(|layer| layer.seen.iter().any(|one| one.head == trigger.head))
                    })
                });
                if met {
                    self.stated_given(law, w);
                }
            }
        }
        self.laws_defined(w);
    }
}

/// What a law's body gives: its truth, and for each cover of triggers the
/// terms it matched.
type LawRead<'m, W> = (<W as Theory<'m>>::Truth, Vec<Vec<<W as Theory<'m>>::Value>>);

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// Gives the law of each recursive function a term read, and of each
    /// such function a law read asks for in turn.
    fn laws_defined(&mut self, w: &mut W) {
        let mut next = 0;
        while let Some(of) = self.memo.defines.get(next).copied() {
            next += 1;
            self.law_given(of, None, true, w);
        }
    }

    /// The place the next law opened has among the laws, which its type
    /// parameters' sorts are kept apart by.
    fn law_number(&self) -> u32 {
        let used = (self.memo.sorts.keys()).filter_map(|(_, by)| match by {
            Some(SortsBy::Law(nth)) => Some(*nth),
            Some(SortsBy::Family(_)) | None => None,
        });
        used.max().map_or(0, |nth| nth + 1)
    }

    /// Gives the domain the law `defined`, once, at every sort of its type
    /// parameters. A law that has no meaning is a doubt only where `met`.
    fn law_given(
        &mut self,
        defined: Defined,
        covers: Option<&[Box<[Trigger]>]>,
        met: bool,
        w: &mut W,
    ) {
        let Some(of) = defined.callable() else {
            return;
        };
        if !self.memo.laws.insert(defined) {
            return;
        }
        let model = self.model;
        let given = Given::new(GivenOf::Law(defined), None, self.model);
        let callable = match opened_body(model.bodies().open(of), of.symbol()) {
            Ok(callable) => callable,
            Err(why) => return self.law_unread(defined, why, met, given, w),
        };
        let locals = callable.params();
        let root = callable.root();
        let (at, root_ty) = (root.at(), root.ty());
        let tys: Vec<TyId> = locals.iter().map(|local| local.ty()).collect();
        let mut head = self.head().under(Opens::Law);
        head.sorts_by = Some(SortsBy::Law(self.law_number()));
        let mut params = Vec::new();
        for (nth, param) in model
            .signed()
            .names()
            .symbols()
            .under::<TypeParamId>(of)
            .iter()
            .enumerate()
        {
            // Each type parameter is a sort unlike every other.
            let sort = self.opaque_sort(OpaqueOf::LawParam(defined, nth), w);
            params.push(sort.clone());
            head.types.push((*param, TypeIs::Sort(sort)));
        }
        let sorted = self.framed(head.clone(), Vec::new(), |s| {
            let mut sorts = Vec::with_capacity(tys.len());
            for ty in &tys {
                sorts.push(s.sort_of(*ty, w)?);
            }
            s.sort_of(root_ty, w)?;
            Ok::<_, Why>(sorts)
        });
        let sorts = match sorted {
            Ok(sorts) => sorts,
            Err(why) => return self.law_unread(defined, why, met, given, w),
        };
        let failed = Cell::new(false);
        let mut quantified = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let each = locals.iter().zip(vars).zip(&tys);
            let read = each
                .map(|((local, var), ty)| {
                    Ok((
                        *local,
                        LocalBound::Value(Meant::answer(var.clone(), *ty, w)?),
                    ))
                })
                .collect::<Result<BoundLocals<'m, W>, Why>>()
                .and_then(|bound| {
                    self.within((head.clone(), bound), Keeps::Reads, at, w, |s, w| {
                        s.law_read(defined, covers, (root, &tys, root_ty), vars, w)
                    })
                });
            match read {
                Ok(read) => read,
                Err(why) if met => (self.truth_or_failed(Err(why), w), Vec::new()),
                // A law no goal term met that does not read is no law of the goal.
                Err(_) => {
                    failed.set(true);
                    (w.truth_of(true), Vec::new())
                }
            }
        };
        let given_law = w.law(&params, &sorts, &mut quantified, met, given);
        if failed.get() || !given_law {
            self.memo.laws.remove(&defined);
            let types = model.signed().types();
            let generic = |ty: &TyId| types.ty(*ty).reads_param();
            (self.memo.funcs)
                .retain(|made| !(made.takes.iter().any(generic) || generic(&made.gives)));
        }
    }

    /// Gives the domain the law the design states as the rule of `law`,
    /// once: at each of its variables' values, its guards imply its body.
    /// A law that does not read is no law of the goal.
    fn stated_given(&mut self, law: &StatedLaw, w: &mut W) {
        let defined = Defined::Rule(law.rule);
        if !self.memo.laws.insert(defined) {
            return;
        }
        let model = self.model;
        let rule = model.handle::<kind::Rule>(law.rule);
        let Some(contract) = rule.stated_law() else {
            self.memo.laws.remove(&defined);
            return;
        };
        let plan = super::forms::law_plan(contract);
        let locals: Vec<_> = plan.vars.iter().map(|(local, ..)| *local).collect();
        let tys: Vec<TyId> = plan.vars.iter().map(|(_, ty, _)| *ty).collect();
        let at = plan.body.at();
        let head = self.head().under(Opens::Law);
        let sorted = self.framed(head.clone(), Vec::new(), |s| {
            (tys.iter())
                .map(|ty| s.sort_of(*ty, w))
                .collect::<Result<Vec<_>, Why>>()
        });
        let Ok(sorts) = sorted else {
            self.memo.laws.remove(&defined);
            return;
        };
        let given = Given::new(GivenOf::Law(defined), None, model);
        let failed = Cell::new(false);
        let mut quantified = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let each = locals.iter().zip(vars).zip(&tys);
            let read = each
                .map(|((local, var), ty)| {
                    let meant = Meant::answer(var.clone(), *ty, w)?;
                    Ok((*local, LocalBound::Value(meant)))
                })
                .collect::<Result<BoundLocals<'m, W>, Why>>()
                .and_then(|bound| {
                    self.within((head.clone(), bound), Keeps::Reads, at, w, |s, w| {
                        let mut premises = Vec::with_capacity(plan.guards.len());
                        for guard in &plan.guards {
                            premises.push(s.truth_term(*guard, w)?);
                        }
                        let body = s.truth_term(plan.body, w)?;
                        let premise = super::truths::all(premises, w);
                        let holds = w.implies(premise, body);
                        let met = |trigger: &Trigger| s.law_trigger(trigger, vars);
                        let triggers = (law.covers.iter())
                            .filter_map(|cover| cover.iter().map(met).collect::<Option<Vec<_>>>())
                            .collect();
                        Ok((holds, triggers))
                    })
                });
            read.unwrap_or_else(|_| {
                failed.set(true);
                (w.truth_of(true), Vec::new())
            })
        };
        let given_law = w.law(&[], &sorts, &mut quantified, false, given);
        if failed.get() || !given_law {
            self.memo.laws.remove(&defined);
        }
    }

    /// Where the law `defined` has no body to read: a doubt where `met`,
    /// and no law given otherwise.
    fn law_unread(&mut self, defined: Defined, why: Why, met: bool, given: Given<'m>, w: &mut W) {
        if met {
            self.assume(Err(why), given, w);
        } else {
            self.memo.laws.remove(&defined);
        }
    }

    /// What the body `root` of the law `defined` says of the variables
    /// `vars`, with the terms of each cover of triggers it met.
    fn law_read(
        &mut self,
        defined: Defined,
        covers: Option<&[Box<[Trigger]>]>,
        (root, tys, root_ty): (TermRef<'m>, &[TyId], TyId),
        vars: &[W::Value],
        w: &mut W,
    ) -> Result<LawRead<'m, W>, Why> {
        let (holds, applied) = match defined {
            Defined::Stated(_) | Defined::Rule(_) => (self.truth_term(root, w)?, None),
            Defined::Call(_) | Defined::Through(..) => {
                let value = self.meant(root, w)?;
                let ty = value.ty;
                let applied = self.law_applied(defined, (tys, root_ty), vars, root.at(), w)?;
                let applied_as = Meant::answer(applied.clone(), ty, w)?;
                let same = self.equal(applied_as, value, root.at(), w)?;
                (same, Some(applied))
            }
        };
        let triggers = match covers {
            None => applied.into_iter().map(|one| vec![one]).collect(),
            Some(covers) => (covers.iter())
                .filter_map(|cover| {
                    let met = |trigger: &Trigger| self.law_trigger(trigger, vars);
                    cover.iter().map(met).collect::<Option<Vec<_>>>()
                })
                .collect(),
        };
        Ok((holds, triggers))
    }

    /// The term of the law's body that `trigger` matches, at the law's
    /// variables, where the body met one.
    fn law_trigger(&self, trigger: &Trigger, vars: &[W::Value]) -> Option<W::Value> {
        let operands: Vec<W::Value> = (trigger.params.iter())
            .filter_map(|at| vars.get(*at).cloned())
            .collect();
        let seen = self.innermost().seen.iter();
        let met = seen
            .into_iter()
            .find(|met| met.head == trigger.head && met.operands == operands);
        met.and_then(|met| met.made.clone())
    }

    /// The call a body's law is of, applied to the law's variables.
    fn law_applied(
        &mut self,
        defined: Defined,
        (tys, root_ty): (&[TyId], TyId),
        vars: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        match defined {
            Defined::Stated(_) | Defined::Rule(_) => {
                Err(Why::Fault(fair_value::CheckerFault::MalformedTerm))
            }
            Defined::Call(of) => {
                let by = self.calling_of(ReadBy::from(of));
                let func = self.func(by, tys, root_ty, w)?;
                let call = CallAt::new(Calling::new(by, self.model), at);
                Ok(w.apply(&func, call, vars))
            }
            Defined::Through(answer, through) => {
                self.answered_on((answer, through), (tys, root_ty), vars, at, w)
            }
        }
    }

    /// The call of the op `answer` defines on the value `members` begins
    /// with, put in the interface sort by `through`, at the rest of
    /// `members`, of the types `tys`, giving one of `result`: the term the
    /// law of the definition's body equals its body.
    fn answered_on(
        &mut self,
        (answer, through): (AnswerId, Injection),
        (tys, result): (&[TyId], TyId),
        members: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let op = (self.model.signed().sigs().of(answer))
            .map_err(|why| Why::Error(why.clone()))?
            .op;
        let interface = self.sort_of(through.to, w)?;
        let (Some((this, rest)), Some((this_ty, rest_tys))) =
            (members.split_first(), tys.split_first())
        else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let this_sort = self.sort_of(*this_ty, w)?;
        let injected = w.inject(this.clone(), &this_sort, &interface);
        let mut takes = vec![through.to];
        takes.extend(rest_tys);
        let by = CallingOf::By(ReadBy::Op(op));
        let func = self.func(by, &takes, result, w)?;
        let mut args = vec![injected];
        args.extend(rest.iter().cloned());
        let call = CallAt::new(Calling::new(by, self.model), at);
        Ok(w.apply(&func, call, &args))
    }
}

/// Each function and definition of `layer` with a body that reaches itself
/// through calls.
fn recursive(layer: &Modelled) -> Vec<Callable> {
    let bodies = layer.bodies();
    let functions = (layer.every::<kind::Fn>())
        .map(|of| of.id())
        .filter(|of| bodies.defines(*of))
        .map(Callable::Fn);
    let methods = (layer.every::<kind::Method>())
        .map(|of| of.id())
        .map(Callable::Method)
        .filter(|of| bodies.sound(*of).is_some());
    let answers = (layer.signed().names().symbols().ids())
        .filter_map(AnswerId::of)
        .map(Callable::Answer)
        .filter(|of| bodies.sound(*of).is_some());
    (functions.chain(methods).chain(answers))
        .filter(|of| layer.is_recursive(Routine::from(*of)))
        .collect()
}

/// Each callable (`fn`, inherent `op`, or `provides` answer) of `layer`
/// whose body, or that of a callable it calls, reads a place.
fn reading(layer: &Modelled) -> BTreeSet<Callable> {
    let bodies = layer.bodies();
    let reads_place = |of: Callable| {
        bodies
            .sound(of)
            .is_some_and(|opened| opened.roots().into_iter().any(TermRef::reads_state))
    };
    let functions = (layer.every::<kind::Fn>())
        .map(|of| of.id())
        .filter(|of| bodies.defines(*of))
        .map(Callable::Fn);
    let methods = (layer.every::<kind::Method>())
        .map(|of| Callable::Method(of.id()))
        .filter(|of| bodies.sound(*of).is_some());
    let answers = (layer.signed().names().symbols().ids())
        .filter_map(AnswerId::of)
        .map(Callable::Answer)
        .filter(|of| bodies.sound(*of).is_some());
    (functions.chain(methods).chain(answers))
        .filter(|of| layer.callables_reached(*of).any(reads_place))
        .collect()
}

/// Each function of `layer` with a body and no type parameter whose value
/// rests on the design's declarations alone: neither it nor a callable it
/// reaches reads a place, a step or a run, calls an op on a value, reaches
/// itself, or is one whose value the world or the run gives.
fn declarative(
    layer: &Modelled,
    recursive: &[Callable],
    reading: &BTreeSet<Callable>,
    observed: &[Callable],
) -> BTreeSet<FnId> {
    let bodies = layer.bodies();
    let symbols = layer.signed().names().symbols();
    let reads_declared = |of: Callable| {
        let Callable::Fn(fn_id) = of else {
            return false;
        };
        let given = layer.vocab().given_fn(fn_id);
        let body_declared = bodies.sound(fn_id).is_none_or(|opened| {
            opened.roots().into_iter().all(|root| {
                root.reads_one_state()
                    && root
                        .calls()
                        .all(|call| matches!(call.callee, Callee::Fn(_)))
            })
        });
        !reading.contains(&of)
            && !observed.contains(&of)
            && !recursive.contains(&of)
            && !matches!(given, Some(GivenFn::Arguments | GivenFn::History))
            && body_declared
    };
    (layer.every::<kind::Fn>())
        .map(|of| of.id())
        .filter(|of| {
            bodies.sound(*of).is_some()
                && symbols
                    .under::<TypeParamId>(Generic::from(Callable::Fn(*of)))
                    .is_empty()
                && layer
                    .callables_reached(Callable::Fn(*of))
                    .all(reads_declared)
        })
        .collect()
}
