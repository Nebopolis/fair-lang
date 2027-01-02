//! A step of a machine as something outside the design recorded it: the state
//! it left, the event it took, the state it went to, and what some places and
//! some of the event's fields held. A session across a step of the machine says
//! whether the step may be the one recorded, for some value of all that the
//! record leaves out.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use fair_lang_base::Rational;
use fair_names::symbols::{FieldId, FnId, Group as _, RecordId, VariantId};
use fair_sema::form::StepOn;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{MachineRef, State, StepGuard, StepRef};
use fair_sema::model::machine::Event;
use fair_sema::model::place::Place;
use fair_terms::{Callee, Form, Pat, PatRef, TermRef, Test};
use fair_types::kind::{Base, TyForm, TyId, kinds};
use fair_types::num::NumBase;
use fair_value::{CheckerFault, EvalValue, Interim, ValueOf};

use super::atom::{Atom, AtomOf};
use super::handles::Why;
use super::session::{Meaning, Meant, Opens, Session, Truthful};
use super::theory::World;
use super::truths;
use crate::eval::{Evaluator, Vocabulary};
use crate::moment::Moment;

/// A value as a record outside the design writes it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Written<'t> {
    /// `true` or `false`.
    Truth(bool),
    /// A whole number.
    Number(i64),
    /// A text, or the name of a variant.
    Word(Cow<'t, str>),
    /// No value.
    Absent,
}

/// The single field of `record` when it carries `via from_text` and has no other fields.
fn single_from_text_field(model: &Modelled, record: RecordId) -> Option<FieldId> {
    let signed = model.signed();
    let field = signed.shapes().from_text_field(record)?;
    let mut fields = signed.names().layouts().fields_of(record)?.ok()?;
    let only = fields.next()?;
    (only == field && fields.next().is_none()).then_some(field)
}

/// `value`, of the type `ty`, as a record writes it: none where a record has
/// no way to.
fn written_as(model: &Modelled, ty: TyId, value: &EvalValue) -> Option<Written<'static>> {
    let written = match value {
        ValueOf::Truth(truth) => Written::Truth(*truth),
        ValueOf::Num(n) => Written::Number(i64::try_from(n.as_int()?).ok()?),
        ValueOf::Text(text) => Written::Word(Cow::Owned(text.to_string())),
        ValueOf::None => Written::Absent,
        ValueOf::Variant(given) => {
            let symbols = model.signed().names().symbols();
            Written::Word(Cow::Owned(symbols.get(given.of()).name().to_string()))
        }
        ValueOf::Record(given) => {
            let field = single_from_text_field(model, given.of())?;
            let ValueOf::Text(text) = value.field(field)? else {
                return None;
            };
            Written::Word(Cow::Owned(text.to_string()))
        }
        _ => return None,
    };
    let is_it = read_as(model, ty, &written).as_ref() == Ok(value);
    is_it.then_some(written)
}

impl fmt::Display for Written<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Written::Truth(truth) => write!(f, "{truth}"),
            Written::Number(n) => write!(f, "{n}"),
            Written::Word(word) => f.write_str(word),
            Written::Absent => f.write_str("none"),
        }
    }
}

/// The value of `ty` that `written` is.
///
/// # Errors
/// Why it is none.
fn read_as(model: &Modelled, ty: TyId, written: &Written<'_>) -> Result<EvalValue, NotRead> {
    let signed = model.signed();
    let types = signed.types();
    match (types.kind(types.unrefined(ty)), written) {
        (TyForm::Optional(_) | TyForm::None(_), Written::Absent) => Ok(ValueOf::None),
        (TyForm::Optional(kinds::Optional(of)), _) => read_as(model, *of, written),
        (TyForm::Base(kinds::BaseOf(Base::Bool)), Written::Truth(truth)) => {
            Ok(ValueOf::Truth(*truth))
        }
        (TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int))), Written::Number(n)) => {
            Ok(ValueOf::Num(Rational::from(i128::from(*n))))
        }
        (TyForm::Base(kinds::BaseOf(Base::Text)), Written::Word(word)) => {
            Ok(ValueOf::Text(word.as_ref().into()))
        }
        (TyForm::Record(form), Written::Word(word))
            if single_from_text_field(model, form.of).is_some() =>
        {
            let field = single_from_text_field(model, form.of).ok_or(NotRead::Unwritten)?;
            EvalValue::record(
                form.of,
                signed.names().layouts(),
                [(field, ValueOf::Text(word.as_ref().into()))],
            )
            .map_err(|_| NotRead::Unwritten)
        }
        (TyForm::Record(form), _) if single_from_text_field(model, form.of).is_some() => {
            Err(NotRead::OfNoValue)
        }
        (TyForm::Enum(form), Written::Word(word)) => {
            let symbols = signed.names().symbols();
            let goes_by = |one: VariantId| {
                symbols.get(one).name().as_str() == word
                    || symbols.path(one.symbol()).to_string() == *word
            };
            let mut each = symbols.variants(form.of).iter().copied();
            let one = each.find(|one| goes_by(*one)).ok_or(NotRead::OfNoValue)?;
            EvalValue::fieldless(one, signed.names().layouts()).map_err(|_| NotRead::Unwritten)
        }
        (
            TyForm::Base(kinds::BaseOf(Base::Bool | Base::Text | Base::Num(NumBase::Int)))
            | TyForm::Enum(_)
            | TyForm::None(_),
            _,
        ) => Err(NotRead::OfNoValue),
        _ => Err(NotRead::Unwritten),
    }
}

/// Whether each value of `ty` can be written as a [`Written`].
fn is_written(model: &Modelled, ty: TyId) -> bool {
    let signed = model.signed();
    let types = signed.types();
    match types.kind(types.unrefined(ty)) {
        TyForm::Optional(kinds::Optional(of)) => is_written(model, *of),
        TyForm::Base(kinds::BaseOf(Base::Bool | Base::Text | Base::Num(NumBase::Int)))
        | TyForm::None(_) => true,
        TyForm::Record(form) => single_from_text_field(model, form.of).is_some(),
        TyForm::Enum(form) => {
            let layouts = signed.names().layouts();
            let mut each = signed.names().symbols().variants(form.of).iter();
            each.all(|one| !layouts.carries(*one))
        }
        _ => false,
    }
}

/// Each value of `ty` as a record writes it, none where it has more than its
/// declaration names.
fn values_of(model: &Modelled, ty: TyId) -> Option<Vec<Written<'static>>> {
    let signed = model.signed();
    let types = signed.types();
    match types.kind(types.unrefined(ty)) {
        TyForm::Base(kinds::BaseOf(Base::Bool)) => Some([false, true].map(Written::Truth).into()),
        TyForm::Optional(kinds::Optional(of)) => {
            let mut each = values_of(model, *of)?;
            each.push(Written::Absent);
            Some(each)
        }
        TyForm::Enum(form) if is_written(model, ty) => {
            let symbols = signed.names().symbols();
            let name = |one: &VariantId| symbols.get(*one).name().to_string();
            let each = symbols.variants(form.of).iter();
            Some(each.map(|one| Written::Word(name(one).into())).collect())
        }
        _ => None,
    }
}

/// Why a written value is no value of what it is recorded of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotRead {
    /// Its type has no such value.
    OfNoValue,
    /// A record has no way to write a value of its type.
    Unwritten,
    /// The machine has no such field, or its step reads no such input.
    OfNothing,
}

/// What a recorded value is of.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Of<'m> {
    /// What a place holds, before the step or after it.
    Held(Place, Moment),
    /// A field of what the event carries.
    Carried(FieldId),
    /// An input of the op that is the event, by its place.
    Given(usize),
    /// What a call with no argument gives, which the design leaves open.
    Called(TermRef<'m>),
}

/// A step of a machine as something outside the design recorded it.
#[derive(Clone, Debug)]
pub struct Recorded<'m> {
    step: StepRef<'m>,
    from: State<'m>,
    event: Event,
    told: Vec<(Of<'m>, TyId, EvalValue)>,
}

/// When a place held what is recorded of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Around {
    /// Before the step.
    Before,
    /// After it.
    After,
}

impl Around {
    const fn moment(self) -> Moment {
        match self {
            Around::Before => Moment::Before,
            Around::After => Moment::After,
        }
    }
}

/// The place of the field `name` of the record that holds the state of
/// `machine`, none where it has no such field.
fn field_of(machine: MachineRef<'_>, name: &str) -> Option<Place> {
    let record = machine.state_record()?;
    let mut each = record.members();
    let field = each.find(|one| one.name().as_str() == name)?;
    let field = FieldId::of(field.id())?;
    let (_, holder) = machine.state().path().split_last()?;
    let path: Vec<fair_sema::model::place::Part> = holder
        .iter()
        .copied()
        .chain([fair_sema::model::place::Part::Field(field)])
        .collect();
    Some(Place::at(machine.state().root(), &path))
}

/// Each field of the record that holds the state of `machine`, by its name.
fn fields_of(machine: MachineRef<'_>) -> Vec<(String, Place)> {
    let record = machine.state_record().into_iter();
    let names = record.flat_map(|record| record.members().map(|one| one.name().to_string()));
    names
        .filter_map(|name| Some((name.clone(), field_of(machine, &name)?)))
        .collect()
}

/// The field `name` of the record of the state of `machine`, with the value
/// `written` of it.
fn read_field(
    machine: MachineRef<'_>,
    name: &str,
    written: &Written<'_>,
) -> Result<(Place, TyId, EvalValue), NotRead> {
    let place = field_of(machine, name).ok_or(NotRead::OfNothing)?;
    let ty = machine.place_ty(&place).ok_or(NotRead::Unwritten)?;
    let value = read_as(machine.model(), ty, written)?;
    Ok((place, ty, value))
}

/// Why `written` is no value of the field `name` of the record of the state of
/// `machine`, none where it is one.
#[must_use]
pub fn unread(machine: MachineRef<'_>, name: &str, written: &Written<'_>) -> Option<NotRead> {
    read_field(machine, name, written).err()
}

/// Each value the field `name` of the record of the state of `machine` may
/// hold, none where it has no such field or that has more values than are
/// named.
#[must_use]
pub fn values_of_field(machine: MachineRef<'_>, name: &str) -> Option<Vec<Written<'static>>> {
    let ty = machine.place_ty(&field_of(machine, name)?)?;
    values_of(machine.model(), ty)
}

/// Whether the pattern `pat` of an event reads what its field `field` carries.
fn names_field(pat: PatRef<'_>, field: FieldId) -> bool {
    match pat.form() {
        Pat::Wild | Pat::Error(_) => false,
        Pat::Any(each) => each.into_iter().any(|one| names_field(one, field)),
        Pat::Test(Test::Arm(_, fields), _) => {
            (fields.into_iter()).any(|(one, pat)| one == field && !matches!(pat.form(), Pat::Wild))
        }
        Pat::Bind(_) | Pat::Test(..) => true,
    }
}

/// Whether `step` writes some of `place`.
fn writes(step: StepRef<'_>, place: &Place) -> bool {
    step.writes().raw().touches(|one| one.meets(place))
}

/// Whether `step` reads some of `place`.
fn reads(step: StepRef<'_>, place: &Place) -> bool {
    let is_of = |one: &Place| one.meets(place);
    step.tests().raw().touches(is_of) || step.reads().raw().touches(is_of)
}

/// Each call with no argument of a function whose value the design leaves open
/// that the guard of `step` or a rule of a call it makes reads.
fn open_calls<'m>(step: StepRef<'m>) -> Vec<(FnId, TermRef<'m>)> {
    let model = step.machine().model();
    let mut read: Vec<TermRef<'m>> = Vec::new();
    if let Ok(StepGuard::Case(case)) = step.step_guard() {
        read.extend(case.holds().chain(case.fails()));
    }
    for (callee, _, _) in step.calls() {
        let doer = callee.declared().as_kind::<kind::DoerDecl>();
        for rule in doer.into_iter().flat_map(|doer| doer.rules()) {
            if let Ok(Some(contract)) = model.bodies().open(rule.id()) {
                read.extend(contract.when().into_iter().chain([contract.then()]));
            }
        }
    }
    let mut calls = Vec::new();
    for term in read.into_iter().flat_map(TermRef::descendants) {
        let Form::Call(Callee::Fn(of), _, args) = term.form() else {
            continue;
        };
        let is_open = || match model.bodies().open(of) {
            Ok(Some(body)) => matches!(body.root().form(), Form::Undecided(_)),
            Ok(None) => true,
            Err(_) => false,
        };
        if args.is_empty() && calls.iter().all(|(one, _)| *one != of) && is_open() {
            calls.push((of, term));
        }
    }
    calls
}

impl<'m> Recorded<'m> {
    /// A step from the state `from` to the state `to` on `event`, as `step`:
    /// none where that leaves another, takes no such event or goes elsewhere.
    #[must_use]
    pub fn of(
        step: StepRef<'m>,
        event: Declared<'m, kind::Event>,
        (from, to): (State<'m>, State<'m>),
    ) -> Option<Recorded<'m>> {
        let takes = step.events().any(|one| one.id() == event.id());
        let goes = if step.stays() {
            from == to
        } else {
            step.entered().contains(&to)
        };
        if !takes || !goes || !step.leaves(from) {
            return None;
        }
        let machine = step.machine();
        let layouts = machine.model().signed().names().layouts();
        let mut told = Vec::new();
        for (state, moment) in [(from, Moment::Before), (to, Moment::After)] {
            let value = EvalValue::fieldless(state.id(), layouts).ok()?;
            let of = Of::Held(machine.state().clone(), moment);
            told.push((of, machine.state_ty(), value));
        }
        Some(Recorded {
            step,
            from,
            event: event.id(),
            told,
        })
    }

    /// The step of the design it is recorded as.
    #[must_use]
    pub const fn step(&self) -> StepRef<'m> {
        self.step
    }

    /// Adds that the field `name` of the record of the machine's state held
    /// `written`: after the step, or after the machine's step before it. The
    /// latter says nothing where something else may have written it since.
    ///
    /// # Errors
    /// Why it cannot.
    pub fn held(&mut self, when: Around, name: &str, written: &Written<'_>) -> Result<(), NotRead> {
        let (place, ty, value) = read_field(self.step.machine(), name, written)?;
        if when == Around::After || self.is_kept_between(&place) {
            self.told.push((Of::Held(place, when.moment()), ty, value));
        }
        Ok(())
    }

    /// Adds that the step took in `written` as `name`: a field of its event by
    /// its name, or a function the design leaves open by its path.
    ///
    /// # Errors
    /// Why it cannot.
    pub fn took(&mut self, name: &str, written: &Written<'_>) -> Result<(), NotRead> {
        let (of, ty) = self.input(name).ok_or(NotRead::OfNothing)?;
        let value = read_as(self.step.machine().model(), ty, written)?;
        self.told.push((of, ty, value));
        Ok(())
    }

    /// The input `name` of the step, with its type.
    fn input(&self, name: &str) -> Option<(Of<'m>, TyId)> {
        let mut each = self.inputs().into_iter();
        let (_, of, ty) = each.find(|(names, ..)| names.iter().any(|one| one == name))?;
        Some((of, ty))
    }

    /// All a record can say of the step beside its states, by its name.
    fn every(&self) -> Vec<(String, Of<'m>, TyId)> {
        let machine = self.step.machine();
        let mut every = Vec::new();
        for (name, place) in fields_of(machine) {
            if let Some(ty) = machine
                .place_ty(&place)
                .filter(|_| place != *machine.state())
            {
                let before = Of::Held(place.clone(), Moment::Before);
                every.push((name.clone(), before, ty));
                every.push((name, Of::Held(place, Moment::After), ty));
            }
        }
        let inputs = self.inputs().into_iter();
        every
            .extend(inputs.filter_map(|(names, of, ty)| Some((names.into_iter().next()?, of, ty))));
        every
    }

    /// Each value the step may take in, with the names a record may give it: the
    /// fields of its event, and what each call with no argument that the design
    /// leaves open gives.
    fn inputs(&self) -> Vec<(Vec<String>, Of<'m>, TyId)> {
        let signed = self.step.machine().model().signed();
        let symbols = signed.names().symbols();
        let event = symbols.path(self.event.symbol());
        let of_event = |name: String| vec![format!("{event}.{name}"), name];
        let mut each = Vec::new();
        match self.event {
            Event::Variant(variant) => {
                let fields = signed.names().layouts().payload_fields(variant);
                for field in fields.into_iter().filter_map(Result::ok).flatten() {
                    let names = of_event(symbols.get(field).name().to_string());
                    let ty = signed.sigs().of(field).ok();
                    each.extend(ty.map(|ty| (names, Of::Carried(field), *ty)));
                }
            }
            Event::Op(op) => {
                if let Ok(sig) = signed.sigs().of(op) {
                    for (nth, input) in sig.inputs.iter().enumerate() {
                        let names = of_event(input.local_name().to_string());
                        each.push((names, Of::Given(nth), input.value.ty));
                    }
                }
            }
        }
        for (of, term) in open_calls(self.step) {
            let names = vec![symbols.path(of.symbol()).to_string()];
            each.push((names, Of::Called(term), term.ty()));
        }
        each
    }

    /// Whether what it says `place` held after the step says what it held
    /// before: the step does not write it, and nothing else says that.
    fn is_as_before(&self, place: &Place) -> bool {
        !writes(self.step, place) && !self.says(place, Around::Before)
    }

    /// It, with no value of a place after the step but the machine's state and
    /// what says what a place held before.
    #[must_use]
    pub fn without_after(&self) -> Recorded<'m> {
        let state = self.step.machine().state();
        let is_kept = |of: &Of<'m>| match of {
            Of::Held(place, moment) => {
                moment.is_before() || place == state || self.is_as_before(place)
            }
            Of::Carried(_) | Of::Given(_) | Of::Called(_) => true,
        };
        Recorded {
            told: (self.told.iter())
                .filter(|(of, ..)| is_kept(of))
                .cloned()
                .collect(),
            ..self.clone()
        }
    }

    /// Whether what `place` holds before the step is what the last step of the
    /// machine left there: no other machine, and nothing beside a step, writes
    /// it.
    fn is_kept_between(&self, place: &Place) -> bool {
        let machine = self.step.machine();
        let model = machine.model();
        let mut others = (model.declared::<kind::Machine>())
            .filter(|one| *one != machine.declared())
            .filter_map(|one| one.model()?.ok());
        !model.changes_beside_steps(place)
            && !others.any(|one| one.steps().any(|step| writes(step, place)))
    }

    /// Each field of the record of the machine's state, and each other place
    /// the step reads or writes, that it does not say the value of. What the
    /// step does not write it holds after as before, so a value recorded there
    /// after the step says the one before, or is held to it where that is what
    /// the step before left.
    fn places_left_out(&self) -> Vec<LeftOut> {
        let machine = self.step.machine();
        let model = machine.model();
        let mut left = Vec::new();
        let fields = fields_of(machine);
        for (name, place) in &fields {
            let is_written = (machine.place_ty(place)).is_some_and(|ty| is_written(model, ty));
            let mut leave = |when, why| {
                left.push(LeftOut {
                    name: name.clone(),
                    when: Some(when),
                    why: if is_written { why } else { Unsaid::Unwritten },
                });
            };
            let is_after = self.says(place, Around::After);
            if !is_after {
                leave(Around::After, Unsaid::Left);
            }
            let is_needed = match (self.is_kept_between(place), writes(self.step, place)) {
                (false, false) => None,
                (true, false) if is_after => Some(Unsaid::Left),
                (true, _) => reads(self.step, place).then_some(Unsaid::Left),
                (false, true) => reads(self.step, place).then_some(Unsaid::Changed),
            };
            if let Some(why) = is_needed.filter(|_| !self.says(place, Around::Before)) {
                leave(Around::Before, why);
            }
        }
        for (when, reach) in [
            (Around::Before, self.step.tests()),
            (Around::Before, self.step.reads()),
            (Around::After, self.step.writes()),
        ] {
            for place in reach.places().into_iter().flatten() {
                let place = place.raw();
                if fields.iter().any(|(_, field)| field.meets(place)) || self.says(place, when) {
                    continue;
                }
                let shown = Atom::held(place, Moment::Before);
                let shown = shown.shown(model.signed().names().symbols());
                let shown = fair_base::Plainly(&shown).to_string();
                left.push(LeftOut {
                    name: shown.trim_matches('`').to_owned(),
                    when: Some(when),
                    why: Unsaid::Unwritten,
                });
            }
        }
        left
    }

    /// Each value the step reads or leaves that it does not say.
    #[must_use]
    pub fn left_out(&self) -> Vec<LeftOut> {
        let model = self.step.machine().model();
        let mut left = self.places_left_out();
        for (names, what, ty) in self.inputs() {
            if self.names_input(&what) && !self.told.iter().any(|(one, ..)| *one == what) {
                let is_written = is_written(model, ty);
                left.push(LeftOut {
                    when: None,
                    why: if is_written {
                        Unsaid::Left
                    } else {
                        Unsaid::Unwritten
                    },
                    name: names.into_iter().next().unwrap_or_default(),
                });
            }
        }
        left.sort();
        left.dedup();
        left
    }

    /// Whether the case that makes the step names the input `what`, or, where
    /// the machine stays as no case takes the event, one of those that may.
    fn names_input(&self, what: &Of<'m>) -> bool {
        let names = |step: StepRef<'m>| {
            let Ok(StepGuard::Case(case)) = step.step_guard() else {
                return false;
            };
            match (case.on(), what) {
                (StepOn::Event(pat), Of::Carried(field)) => names_field(pat, *field),
                (StepOn::Op(served), Of::Given(nth)) => {
                    let bound = served.inputs.get(*nth).and_then(|one| one.local());
                    bound.is_some() || (*nth == 0 && served.fields.is_some())
                }
                _ => false,
            }
        };
        match what {
            Of::Called(_) => true,
            Of::Held(..) => false,
            Of::Carried(_) | Of::Given(_) if self.step.is_case() => names(self.step),
            Of::Carried(_) | Of::Given(_) => (self.step.machine().steps())
                .filter(|one| one.is_case() && one.leaves(self.from))
                .filter(|one| one.events().any(|event| event.id() == self.event))
                .any(names),
        }
    }

    /// What it says the step is taken from: the value of each field the step
    /// reads and of each input, by its path.
    #[must_use]
    pub fn taken_from(&self) -> BTreeMap<String, String> {
        let machine = self.step.machine();
        let said = |ty, value| written_as(machine.model(), ty, value).map(|one| one.to_string());
        let fields = fields_of(machine);
        let inputs = self.inputs();
        let name = |what: &Of<'m>| match what {
            Of::Held(place, moment) => {
                let is_from = moment.is_before() || self.is_as_before(place);
                let mut each = fields.iter().filter(|(_, one)| one == place);
                let (name, _) = each.next().filter(|_| place != machine.state())?;
                (is_from && reads(self.step, place)).then(|| name.clone())
            }
            Of::Carried(_) | Of::Given(_) | Of::Called(_) => {
                let (names, ..) = inputs.iter().find(|(_, one, _)| one == what)?;
                names.first().cloned()
            }
        };
        (self.told.iter())
            .filter_map(|(what, ty, value)| Some((name(what)?, said(*ty, value)?)))
            .collect()
    }

    /// What a record calls the input `name` of the step in full.
    #[must_use]
    pub fn input_name(&self, name: &str) -> Option<String> {
        let mut each = self.inputs().into_iter();
        let (names, ..) = each.find(|(names, ..)| names.iter().any(|one| one == name))?;
        names.into_iter().next()
    }

    /// Each value the input `name` of the step may be, none where it has no
    /// such input or that has more values than are named.
    #[must_use]
    pub fn values_of_input(&self, name: &str) -> Option<Vec<Written<'static>>> {
        let (_, ty) = self.input(name)?;
        values_of(self.step.machine().model(), ty)
    }

    /// Whether it says what `place`, or a place around it, held.
    fn says(&self, place: &Place, when: Around) -> bool {
        self.told.iter().any(|(of, ..)| match of {
            Of::Held(one, moment) => *moment == when.moment() && one.holds(place),
            Of::Carried(_) | Of::Given(_) | Of::Called(_) => false,
        })
    }
}

/// Where a machine stood between two steps of a run.
#[derive(Clone, Debug)]
pub struct Stood<'m> {
    /// The state it was in.
    pub state: State<'m>,
    /// What is known of the other fields of the record of its state, as a
    /// record writes it.
    pub fields: BTreeMap<String, Written<'static>>,
}

impl<'m> Stood<'m> {
    /// Where `machine` stood as `holds` has each place: none where that does
    /// not say its state.
    pub(super) fn of(
        machine: MachineRef<'m>,
        holds: impl Fn(&Place) -> Option<EvalValue>,
    ) -> Option<Stood<'m>> {
        let of = holds(machine.state())?;
        let ValueOf::Variant(of) = &of else {
            return None;
        };
        let state = machine.states().find(|state| state.id() == of.of())?;
        let written = |place: &Place| {
            let ty = machine.place_ty(place)?;
            written_as(machine.model(), ty, &holds(place)?)
        };
        let fields = fields_of(machine).into_iter();
        let fields = fields
            .filter(|(_, place)| place != machine.state())
            .filter_map(|(name, place)| Some((name, written(&place)?)))
            .collect();
        Some(Stood { state, fields })
    }
}

/// All that a record can say of one step a machine may take beside its states:
/// each other field of the record of the machine's state, and each input, that
/// the step has a value for.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Filled {
    /// What each field held before it.
    pub before: BTreeMap<String, Written<'static>>,
    /// What each field held after it.
    pub after: BTreeMap<String, Written<'static>>,
    /// What each input was, by its path.
    pub inputs: BTreeMap<String, Written<'static>>,
}

impl<'m, V: Vocabulary<'m>> Session<'m, Evaluator<'m, V>> {
    /// All that a record can say of the step the session is across, which `of`
    /// names, as `w` has it.
    pub(super) fn filled(&mut self, of: &Recorded<'m>, w: &mut Evaluator<'m, V>) -> Filled {
        self.ensure_taking(w);
        let model = of.step.machine().model();
        let mut filled = Filled::default();
        for (name, what, ty) in of.every() {
            let value = Session::whole_of(self.told_value(of, (&what, ty), w)).ok();
            let written = value.and_then(|value| written_as(model, ty, &value));
            let into = match what {
                Of::Held(_, moment) if moment.is_before() => &mut filled.before,
                Of::Held(..) => &mut filled.after,
                Of::Carried(_) | Of::Given(_) | Of::Called(_) => &mut filled.inputs,
            };
            into.extend(written.map(|written| (name, written)));
        }
        filled
    }
}

/// Something a step reads or leaves that a record of it does not say.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LeftOut {
    /// What a record calls it.
    pub name: String,
    /// When it held what is left out, none for an input.
    pub when: Option<Around>,
    /// Why it does not.
    pub why: Unsaid,
}

/// Why a record does not say something of a step.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Unsaid {
    /// It could, and leaves it out.
    Left,
    /// It has no way to write such a value.
    Unwritten,
    /// Something else may have changed it since the machine's step before.
    Changed,
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// That the step the session is across is taken as `of` records it.
    pub fn is_recorded(&mut self, of: &Recorded<'m>, w: &mut W) -> W::Truth {
        self.ensure_taking(w);
        let taken = (self.given.takings().iter())
            .find(|one| one.event == Some(of.event))
            .map(|one| one.holds.clone());
        let mut each = vec![Ok(taken.unwrap_or_else(|| w.truth_of(false)))];
        for (what, ty, value) in &of.told {
            each.push(self.is_told(of, (what, *ty, value), w));
        }
        let all = truths::all_truthful(each, w);
        self.truth_or_failed(all, w)
    }

    /// Reads all that a record can say of the step `of` names, so each has a
    /// value its type allows wherever the step is taken.
    pub fn reads_all(&mut self, of: &Recorded<'m>, w: &mut W) {
        for (_, what, ty) in of.every() {
            // One that does not read has no value.
            let _ = self.told_value(of, (&what, ty), w);
        }
    }

    /// That `what`, of the type `ty`, is `value`.
    fn is_told(
        &mut self,
        of: &Recorded<'m>,
        (what, ty, value): (&Of<'m>, TyId, &EvalValue),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = of.step.at();
        let read = self.told_value(of, (what, ty), w)?;
        let known = Meant::known(Interim::from(value.clone()), self.resolved(ty));
        self.equal(read, known, at, w)
    }

    /// What `what`, of the type `ty`, is in the step.
    fn told_value(
        &mut self,
        of: &Recorded<'m>,
        (what, ty): (&Of<'m>, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let at = of.step.at();
        match what {
            Of::Held(place, moment) => self.atom(&Atom::held(place, *moment), ty, at, w),
            Of::Carried(field) => {
                let sigs = self.model.signed().sigs();
                let on = (sigs.of(of.step.machine().declared().id()).ok()).and_then(|sig| sig.on);
                let on = on.ok_or(Why::Fault(CheckerFault::MalformedTerm))?;
                let value = self.event_value(of.event, (on, on), at, w)?;
                self.read_field(value, *field, on, w)
            }
            Of::Given(nth) => {
                let Event::Op(op) = of.event else {
                    return Err(Why::Fault(CheckerFault::MalformedTerm));
                };
                self.atom(&Atom::of(AtomOf::OpArg(op, *nth)), ty, at, w)
            }
            Of::Called(term) => {
                let across = (Moment::Before, Some(Moment::After));
                let goal = self.head().over(Opens::Goal, across);
                self.framed(goal, Vec::new(), |session| session.meant(*term, w))
            }
        }
    }
}
