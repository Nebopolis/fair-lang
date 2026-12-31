//! Elaborated bodies (`Body`) and their opened handles (`Opened`, `Viewed`,
//! `Contract`).

use fair_base::Is;
use fair_lang_base::{Diagnosed, Diags, Id, Reported};
use fair_names::symbols::forms::FormLocal;
use fair_names::symbols::{Callable, Doer, EffectId, FieldId, FnId, RuleId, Sym};
use fair_types::asks::RefineId;

use crate::form::shaped::Form;
use crate::form::{
    AttrParts, AttrSite, BodyKey, CondParts, EffectParts, FnParts, KeptRule, StepLine, StepParts,
    ValueParts, Valued,
};
use crate::model::handles::MachineRef;
use crate::model::machine::{Asked, Event, subset_events};

pub use fair_terms::{ArgRelation, Callee, HandsOn, Lists, RecursionCall};
use fair_terms::{CallRef, LocalRef, PatRef, RunClaim, TermRef, Terms};

/// The id of a body among the bodies of std and of a design.
pub(crate) type BodyId = Id<Body>;

/// The elaborated expressions of one form with everything they bind.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Body {
    pub(crate) terms: Terms,
    pub(crate) form: Form,
}

impl Body {
    /// What names the body.
    pub(crate) fn key(&self) -> BodyKey {
        self.form.key()
    }
}

/// A sound body opened by its key, with the parts of its form.
#[derive(Debug)]
#[non_exhaustive]
pub struct Opened<'b, P: ?Sized> {
    pub(crate) terms: &'b Terms,
    pub(crate) parts: &'b P,
}

impl<P: ?Sized> Clone for Opened<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: ?Sized> Copy for Opened<'_, P> {}

/// A body that holds errors, with the parts of its form.
#[derive(Debug)]
pub(crate) struct Unsound<'b, P: ?Sized> {
    body: &'b Body,
    parts: &'b P,
    error: &'b Reported,
}

impl<'b, P: ?Sized> Unsound<'b, P> {
    /// The error the body is shown by.
    #[must_use]
    pub(crate) const fn error(&self) -> &'b Reported {
        self.error
    }
}

impl<P: ?Sized> Clone for Unsound<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: ?Sized> Copy for Unsound<'_, P> {}

/// A body found by its key with the parts of its form: sound or holding errors.
#[derive(Debug, Is)]
#[is(on = Viewed, no_eq)]
pub(crate) enum Viewing<'b, P: ?Sized> {
    /// No term and no pattern of it is an error.
    Sound(Opened<'b, P>),
    /// It holds errors.
    Unsound(Unsound<'b, P>),
}

/// A body found by its key with the parts of its form, whether it is sound
/// or holds errors.
#[derive(Debug)]
pub struct Viewed<'b, P: ?Sized>(pub(crate) Viewing<'b, P>);

impl<P: ?Sized> Clone for Viewed<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: ?Sized> Copy for Viewed<'_, P> {}

impl<P: ?Sized> Clone for Viewing<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: ?Sized> Copy for Viewing<'_, P> {}

impl<'b, P: ?Sized> From<Opened<'b, P>> for Viewed<'b, P> {
    fn from(opened: Opened<'b, P>) -> Self {
        Viewed(Viewing::Sound(opened))
    }
}

impl<'b, P: ?Sized> Viewed<'b, P> {
    /// `body` with `parts`, by its state.
    pub(crate) fn of(body: &'b Body, parts: &'b P) -> Viewed<'b, P> {
        Viewed(match body.terms.error() {
            None => Viewing::Sound(Opened::new(&body.terms, parts)),
            Some(error) => Viewing::Unsound(Unsound { body, parts, error }),
        })
    }

    /// The parts of its form.
    #[must_use]
    pub(crate) const fn parts(&self) -> &'b P {
        match &self.0 {
            Viewing::Sound(opened) => opened.parts,
            Viewing::Unsound(unsound) => unsound.parts,
        }
    }

    /// The body's terms as built, whatever its state.
    #[must_use]
    pub(crate) const fn built(&self) -> &'b Terms {
        match &self.0 {
            Viewing::Sound(opened) => opened.terms,
            Viewing::Unsound(unsound) => &unsound.body.terms,
        }
    }

    /// The body opened, where it is sound.
    ///
    /// # Errors
    /// It holds errors, with the error it is shown by.
    pub(crate) fn opened(&self) -> Result<Opened<'b, P>, &'b Reported> {
        match &self.0 {
            Viewing::Sound(opened) => Ok(*opened),
            Viewing::Unsound(unsound) => Err(unsound.error()),
        }
    }
}

impl<P: ?Sized> PartialEq for Viewed<'_, P> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.built(), other.built())
    }
}

impl<P: ?Sized> Eq for Viewed<'_, P> {}

impl<P: ?Sized> Diagnosed for Viewed<'_, P> {
    fn diags<'a>(&'a self, out: &mut Diags<'a>) {
        self.built().diags(out);
        if let Viewing::Unsound(unsound) = &self.0 {
            unsound.body.form.diags(out);
        }
    }
}

/// A rule's body: what it binds, its `when` and what it states.
pub type Contract<'b> = Opened<'b, KeptRule>;

impl<'b, P: ?Sized> Opened<'b, P> {
    pub(crate) const fn new(terms: &'b Terms, parts: &'b P) -> Opened<'b, P> {
        Opened { terms, parts }
    }

    /// The body's elaborated terms.
    #[must_use]
    pub(crate) const fn terms(&self) -> &'b Terms {
        self.terms
    }

    /// The declaration that owns this body.
    #[must_use]
    pub fn owner(&self) -> Sym {
        self.terms.owner()
    }

    /// Every root term of this body.
    pub fn roots(&self) -> impl Iterator<Item = TermRef<'b>> + use<'b, P> {
        self.terms.roots()
    }

    /// The form-bound local `form` of this body, if bound.
    #[must_use]
    pub fn form_local(&self, form: FormLocal) -> Option<LocalRef<'b>> {
        self.terms.form_local(form)
    }
}

impl<'b> Opened<'b, AttrParts> {
    /// The term written for `field` on this attribute site, if present.
    #[must_use]
    pub fn given(&self, field: FieldId) -> Option<TermRef<'b>> {
        let given = &self.parts.of()?.given;
        let (_, term) = given.iter().find(|(one, _)| *one == field)?;
        Some(self.terms.term(*term))
    }

    /// The local of each parameter of what carries it, in the signature's order.
    #[must_use]
    pub fn params(&self) -> Box<[LocalRef<'b>]> {
        let params = self.parts.of().map(|of| &of.params);
        (params.into_iter().flatten())
            .map(|id| self.terms.local(*id))
            .collect()
    }
}

macro_rules! one_expr {
    ($($parts:ty),*) => {$(
        impl<'b> Opened<'b, $parts> {
            /// The expression.
            #[must_use]
            pub fn root(&self) -> TermRef<'b> {
                self.terms.term(self.parts.root)
            }
        }
    )*};
}

one_expr!(FnParts, CondParts, ValueParts);

impl<'b> Opened<'b, FnParts> {
    /// The local of each parameter, in the signature's order.
    #[must_use]
    pub fn params(&self) -> Box<[LocalRef<'b>]> {
        self.parts
            .params
            .iter()
            .map(|id| self.terms.local(*id))
            .collect()
    }

    /// Everything this body reads that another gives, with what of its parameters it hands
    /// on, where `lists` says what each function called lists.
    pub(crate) fn recursion_calls(
        &self,
        lists: &dyn Fn(CallRef<'b>) -> Lists,
    ) -> Vec<RecursionCall> {
        self.root().recursion_calls(&self.params(), lists)
    }

    /// How each member of the list or set that this body gives stands to its parameters,
    /// where `lists` says the same of each function called.
    pub(crate) fn lists(&self, lists: &dyn Fn(CallRef<'b>) -> Lists) -> Lists {
        self.root().lists(&self.params(), lists)
    }
}

impl<'b> Opened<'b, CondParts> {
    /// `self`, where the condition binds it.
    #[must_use]
    pub fn itself(&self) -> Option<LocalRef<'b>> {
        self.parts.itself.local().map(|id| self.terms.local(id))
    }

    /// Everything this condition reads that another body gives, with what of `self` it hands
    /// on, where `lists` says what each function called lists.
    pub(crate) fn recursion_calls(
        &self,
        lists: &dyn Fn(CallRef<'b>) -> Lists,
    ) -> Vec<RecursionCall> {
        self.root().recursion_calls(self.itself().as_slice(), lists)
    }
}

impl<'b> Opened<'b, EffectParts> {
    /// The local of each parameter, in the signature's order.
    #[must_use]
    pub fn params(&self) -> Box<[LocalRef<'b>]> {
        self.parts
            .params
            .iter()
            .map(|id| self.terms.local(*id))
            .collect()
    }

    /// Each term its `writes` names.
    pub fn writes(&self) -> impl Iterator<Item = TermRef<'b>> + use<'b> {
        let terms = self.terms;
        self.parts.writes.iter().map(move |term| terms.term(*term))
    }

    /// Each call its `do` list makes, an unwind left out.
    pub(crate) fn calls(&self) -> impl Iterator<Item = CallRef<'b>> + use<'b> {
        let terms = self.terms;
        (self.parts.does.iter()).filter_map(move |one| terms.term(one.call()?).as_call())
    }

    /// Everything the calls of its `do` list read that another body gives, themselves
    /// included, with what of its parameters each hands on, where `lists` says what each
    /// function called lists.
    pub(crate) fn recursion_calls(
        &self,
        lists: &dyn Fn(CallRef<'b>) -> Lists,
    ) -> Vec<RecursionCall> {
        let params = self.params();
        let each = (self.calls()).map(|call| call.term.recursion_calls(&params, lists));
        each.flatten().collect()
    }
}

/// The form locals bound by an op rule: `this`, each input parameter in order,
/// and `answer`.
#[derive(Clone, Debug)]
pub struct AnsweringLocals<'b> {
    /// `this`, the value that answers.
    pub this: Option<LocalRef<'b>>,
    /// The op's input parameters, in signature order (`None` where unused).
    pub inputs: Vec<Option<LocalRef<'b>>>,
    /// `answer`, what the op answers with.
    pub answer: Option<LocalRef<'b>>,
}

impl<'b> Opened<'b, KeptRule> {
    /// Whether its `when` names a step: an op, an event or a subset.
    #[must_use]
    pub fn names_steps(&self) -> bool {
        self.parts.parts.names_steps()
    }

    /// How a step of `machine` that takes `event` asks it: on every step
    /// where its `when` names none; else not at all, on each step, or where
    /// the step's event value matches the pattern of its fields as a
    /// transition's `on` pattern does, with the pattern, whose binds `when`
    /// and `then` read.
    #[must_use]
    pub fn asked(&self, machine: MachineRef<'_>, event: Event) -> Asked<PatRef<'b>> {
        let held = |subset| subset_events(machine.model, machine.of, subset);
        let asked = self.parts.parts.asked(event, held);
        asked.map(|pat| self.terms.pat(pat))
    }

    /// The local of each parameter of the function or effect the rule is under.
    #[must_use]
    pub fn params(&self) -> Box<[LocalRef<'b>]> {
        self.parts
            .parts
            .params()
            .iter()
            .map(|id| self.terms.local(*id))
            .collect()
    }

    /// The effect or the writing definition it stands under.
    #[must_use]
    pub fn doer(&self) -> Option<Doer> {
        self.parts.parts.doer()
    }

    /// `result`, where the rule is under a routine that gives one.
    #[must_use]
    pub fn result(&self) -> Option<LocalRef<'b>> {
        self.parts.parts.result().map(|id| self.terms.local(id))
    }

    /// `this`, each input parameter, and `answer`, where a rule whose `when` names ops reads them.
    #[must_use]
    pub fn answering(&self) -> AnsweringLocals<'b> {
        let parts = &self.parts.parts;
        AnsweringLocals {
            this: parts.this.local().map(|id| self.terms.local(id)),
            inputs: parts
                .inputs
                .iter()
                .map(|bound| bound.local().map(|id| self.terms.local(id)))
                .collect(),
            answer: parts.answer.local().map(|id| self.terms.local(id)),
        }
    }

    /// The condition of its `when`.
    #[must_use]
    pub fn when(&self) -> Option<TermRef<'b>> {
        self.parts.parts.when.map(|id| self.terms.term(id))
    }

    /// What it states.
    #[must_use]
    pub fn then(&self) -> TermRef<'b> {
        self.terms.term(self.parts.parts.then)
    }

    /// What its `then` claims over a run, where it is one of the claims the
    /// progress check reads.
    #[must_use]
    pub fn run_claim(&self) -> Option<RunClaim<'b>> {
        self.then().run_claim()
    }

    /// What it takes, assumes and states over values; none where it names a
    /// step or reads state, which a machine or an effect holds.
    #[must_use]
    pub fn claim(&self) -> Option<Claim<'b>> {
        let when = self.when();
        if self.names_steps() || self.then().reads_state() || when.is_some_and(TermRef::reads_state)
        {
            return None;
        }
        Some(self.premised())
    }

    /// What it takes, assumes and states, split as [`Opened::claim`] splits a
    /// rule over values, whatever it reads: a machine's check of a rule over
    /// its state reads the same premise.
    #[must_use]
    pub fn premised(&self) -> Claim<'b> {
        let when = self.when();
        let mut inputs = Vec::new();
        let mut premise: Vec<TermRef<'b>> = when.into_iter().collect();
        let mut consequent = read_past(self.then());
        while let Some(every) = consequent.quantified_type() {
            inputs.extend(every.vars());
            premise.extend(every.filter);
            consequent = read_past(every.body);
        }
        while let fair_terms::Form::Op(fair_terms::Operation::Logic(
            fair_terms::Logic::Implies,
            [lhs, rhs],
        )) = consequent.form()
        {
            premise.push(lhs);
            consequent = read_past(rhs);
        }
        Claim {
            inputs,
            premise,
            consequent,
        }
    }
}

/// What a rule over values takes, assumes and states, as [`Opened::claim`]
/// reads it.
#[derive(Clone, Debug)]
pub struct Claim<'b> {
    /// Each local of the outer `∀` over a type its `then` opens with, in
    /// order: the values a check of it is given.
    pub inputs: Vec<LocalRef<'b>>,
    /// Its `when`, each such `∀`'s filter, then each antecedent of the
    /// implications its `then` chains next, in order.
    pub premise: Vec<TermRef<'b>>,
    /// What it states where its premise holds.
    pub consequent: TermRef<'b>,
}

/// The term `term` reads, past narrowing and coercion.
pub(crate) fn read_past(mut term: TermRef<'_>) -> TermRef<'_> {
    while let fair_terms::Form::Narrowed(inner)
    | fair_terms::Form::Op(fair_terms::Operation::Coerce(_, inner)) = term.form()
    {
        term = inner;
    }
    term
}

/// What names a body of one form, which [`crate::elaborated::Bodies::open`] opens
/// with the parts of its form.
pub trait Opens: Copy {
    /// The parts of the form its body is of.
    type Parts: ?Sized + 'static;

    /// Opens the body of `self` in `bodies`, whether sound or holding errors.
    fn view_in(self, bodies: &crate::elaborated::Bodies) -> Option<Viewed<'_, Self::Parts>>;
}

/// Internal body-key mapping for scanning all bodies in [`crate::elaborated::Bodies`].
pub(crate) trait Keyed: Opens {
    /// The key the body is kept under.
    fn key(self) -> BodyKey;

    /// The key of `body` and the parts of its form, where it is of this key's form.
    fn opened(body: &Body) -> Option<(Self, &Self::Parts)>;
}

mod opens {
    use super::{
        AttrParts, AttrSite, Body, BodyKey, Callable, CondParts, Doer, EffectId, EffectParts, FnId,
        FnParts, KeptRule, Keyed, Opens, RefineId, RuleId, StepLine, StepParts, ValueParts, Valued,
        Viewed,
    };
    use crate::elaborated::Bodies;

    macro_rules! impl_opens {
        ($($key:ty => $parts:ty;)*) => {$(
            impl Opens for $key {
                type Parts = $parts;

                fn view_in(self, bodies: &Bodies) -> Option<Viewed<'_, $parts>> {
                    bodies.view_keyed(self)
                }
            }
        )*};
    }

    impl_opens! {
        FnId => FnParts;
        Callable => FnParts;
        Doer => EffectParts;
        RefineId => CondParts;
        Valued => ValueParts;
        RuleId => KeptRule;
        EffectId => EffectParts;
        StepLine => StepParts;
        AttrSite => AttrParts;
        BodyKey => ();
    }

    impl Keyed for FnId {
        fn key(self) -> BodyKey {
            BodyKey::Fn(self)
        }

        fn opened(body: &Body) -> Option<(FnId, &FnParts)> {
            let BodyKey::Fn(function) = body.key() else {
                return None;
            };
            Some((function, body.form.as_function()?))
        }
    }

    impl Keyed for Callable {
        fn key(self) -> BodyKey {
            BodyKey::from(self)
        }

        fn opened(body: &Body) -> Option<(Callable, &FnParts)> {
            body.form.as_function().map(|parts| (parts.of, parts))
        }
    }

    impl Keyed for Doer {
        fn key(self) -> BodyKey {
            BodyKey::from(self)
        }

        fn opened(body: &Body) -> Option<(Doer, &EffectParts)> {
            body.form.as_effect().map(|parts| (parts.effect, parts))
        }
    }

    impl Keyed for RefineId {
        fn key(self) -> BodyKey {
            BodyKey::Refinement(self)
        }

        fn opened(body: &Body) -> Option<(RefineId, &CondParts)> {
            body.form.as_refinement().map(|parts| (parts.of, parts))
        }
    }

    impl Keyed for Valued {
        fn key(self) -> BodyKey {
            BodyKey::Value(self)
        }

        fn opened(body: &Body) -> Option<(Valued, &ValueParts)> {
            body.form.as_value().map(|parts| (parts.of, parts))
        }
    }

    impl Keyed for RuleId {
        fn key(self) -> BodyKey {
            BodyKey::Rule(self)
        }

        fn opened(body: &Body) -> Option<(RuleId, &KeptRule)> {
            body.form.as_rule().map(|rule| (rule.parts.rule, rule))
        }
    }

    impl Keyed for EffectId {
        fn key(self) -> BodyKey {
            BodyKey::Effect(self)
        }

        fn opened(body: &Body) -> Option<(EffectId, &EffectParts)> {
            let BodyKey::Effect(effect) = body.key() else {
                return None;
            };
            Some((effect, body.form.as_effect()?))
        }
    }

    impl Keyed for StepLine {
        fn key(self) -> BodyKey {
            BodyKey::Transition(self)
        }

        fn opened(body: &Body) -> Option<(StepLine, &StepParts)> {
            body.form
                .as_transition()
                .map(|parts| (StepLine(parts.at), parts))
        }
    }

    impl Keyed for AttrSite {
        fn key(self) -> BodyKey {
            BodyKey::Attribute(self)
        }

        fn opened(body: &Body) -> Option<(AttrSite, &AttrParts)> {
            body.form.attribute()
        }
    }

    impl Keyed for BodyKey {
        fn key(self) -> BodyKey {
            self
        }

        fn opened(body: &Body) -> Option<(BodyKey, &())> {
            Some((body.key(), &()))
        }
    }
}
