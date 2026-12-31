//! The one relation between two types. [`Relation::fit`] says whether a
//! value of one type stands where another is asked, and how. Whether two
//! types share no value, and the type two types both fit, are read off
//! it and off the same walk over what types hold, so the three agree.
//!
//! The relation is a function of two [`TyForm`]s, so it is a match and
//! no trait over the forms. Each match names every form of the first
//! type, and no arm takes "any other form" of both, so a form added
//! fails to compile where a rule must be written for it.

use fair_base::{Cited, CitedText, Parts};
use fair_lang_base::{Diagnosed, Leaf, MapParts, Reported};
use fair_names::symbols::{
    EnumId, Group as _, InterfaceId, ProvisionId, RecordId, Symbols, TypeParamId,
};

use crate::Signatures;
use crate::asks::{Records, RefineId, TypeFrame};
use crate::kind::{
    Base, EnumHeld, Holes, NameTarget, NoVar, RefTy, Solved, TyForm, TyId, TyVar, TypeOf, Types,
    kinds,
};
use crate::provide::heads::ProviderHead;
use crate::provide::{Provisions, one};
use crate::taken::{Arrived, Headed};
use fair_names::language::NodeKind;

pub mod compare;
mod unfit;

use unfit::Why;

/// A provision a value of a type reads, as the type reads it.
#[derive(Clone, Debug)]
pub struct ProvidedBy<V: TyVar = NoVar> {
    /// The provision.
    pub by: ProvisionId,
    /// The interface it states.
    pub of: InterfaceId,
    /// The provider's type parameters, each with what it stands for in the type.
    pub params: Vec<TypeParamId>,
    /// What each of the parameters stands for in the type.
    pub args: Vec<TyId<V>>,
    /// The interface it states at its arguments, over the provider's type parameters.
    pub interface: TyId<V>,
}

/// The innermost two types that do not fit, and why.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Mismatch<V = NoVar> {
    /// The type had.
    pub(crate) have: TyId<V>,
    /// The type asked.
    pub(crate) want: TyId<V>,
    /// Why the one does not fit the other.
    pub(crate) why: Why,
}

/// `ty` as a message says it, each variable as `solved` says it stands.
fn said_as<V: TyVar>(
    types: &mut Types<V>,
    solved: &impl Solved<V>,
    symbols: &Symbols,
    ty: TyId<V>,
) -> CitedText<Cited> {
    let ty = types.rebuild(ty, solved);
    types.said(ty, symbols)
}

impl<V: TyVar> Mismatch<V> {
    /// The words of the mismatch of `have` with `want`, each type rebuilt
    /// by what `solved` says its variables stand for, and each provision
    /// named from `sigs`.
    #[must_use]
    pub(crate) fn said(
        &self,
        (have, want): (TyId<V>, TyId<V>),
        types: &mut Types<V>,
        solved: &impl Solved<V>,
        sigs: Signatures<'_>,
    ) -> CitedText<Cited> {
        let symbols = sigs.symbols;
        let had = said_as(types, solved, symbols, have);
        let asked = said_as(types, solved, symbols, want);
        let why = match self.why {
            Why::Other => "",
            Why::ListForSet => ": a list is no set",
            Why::SetForList => ": a set is no list",
            Why::TextForPath => ": a text that is not written out is no path",
            Why::MayBeNone => ": it may be none",
            Why::NoArm => ": no arm of the sum takes it",
            Why::NotTaken => ": the record takes no fields from the one asked",
            Why::Variants => ": it holds variants the type asked does not",
            Why::CarriesFields => {
                ": its enum has variants with fields, and `KIND[variant]` takes a variant of it"
            }
            Why::Reference => ": it names other nodes than the ones asked",
            Why::NotProvided => ": no provision of the type states the interface",
            Why::Provisions(one, other) => {
                let (one, other) = (
                    types.provision_said(sigs, one),
                    types.provision_said(sigs, other),
                );
                return CitedText::new()
                    .text("a ")
                    .then(&asked)
                    .text(" is asked here, and this is a ")
                    .then(&had)
                    .text(": two of its provisions would both answer, provides ")
                    .then(&one)
                    .text(" and provides ")
                    .then(&other);
            }
        };
        let mut out = CitedText::new()
            .text("a ")
            .then(&asked)
            .text(" is asked here, and this is a ")
            .then(&had)
            .text(why);
        let inner = (self.have, self.want);
        if inner != (have, want)
            && (
                types.rebuild(inner.0, solved),
                types.rebuild(inner.1, solved),
            ) != (types.rebuild(have, solved), types.rebuild(want, solved))
        {
            let had = said_as(types, solved, symbols, inner.0);
            let asked = said_as(types, solved, symbols, inner.1);
            out = out
                .text(" (")
                .then(&had)
                .text(" where ")
                .then(&asked)
                .text(" is asked)");
        }
        out
    }
}

/// Which side of a relation a type stands on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum RelSide {
    /// The type had.
    Have,
    /// The type asked.
    Want,
}

/// A variable the answer waits for, and the type that would settle it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Waits<V = NoVar> {
    /// The variable.
    pub var: V,
    /// The side it stands on.
    pub(crate) side: RelSide,
    /// The type it stands against, as the record that writes it reads it.
    against: TyId<V>,
    /// What each type parameter `against` is written over stands for,
    /// innermost record first.
    frames: Vec<TypeArgsOf<V>>,
}

/// The type parameters of one record, and the type that stands for each.
type TypeArgsOf<V> = (Box<[TypeParamId]>, Box<[TyId<V>]>);

impl<V: TyVar> Waits<V> {
    fn new(var: &V, side: RelSide, against: TypeIn<'_, V>) -> Waits<V> {
        let mut frames = Vec::new();
        let mut env = against.env;
        while let Some(frame) = env {
            frames.push((frame.params.into(), frame.args.into()));
            env = frame.outer;
        }
        Waits {
            var: var.clone(),
            side,
            against: against.ty,
            frames,
        }
    }

    /// The type the variable stands against, with each type parameter of
    /// a record it was read through replaced by what stands for it. So
    /// no type parameter of another declaration reaches what solves the
    /// variable.
    pub fn against(&self, types: &mut Types<V>) -> TyId<V> {
        let mut ty = self.against;
        for (params, args) in &self.frames {
            ty = types.subst(ty, params, args);
        }
        ty
    }

    /// The same wait, read from the other side.
    fn flipped(mut self) -> Waits<V> {
        self.side = match self.side {
            RelSide::Have => RelSide::Want,
            RelSide::Want => RelSide::Have,
        };
        self
    }
}

/// What a question about two types gives.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Answer<Y, V = NoVar> {
    /// It holds, with what shows it.
    Yes(Y),
    /// It does not hold.
    No(Mismatch<V>),
    /// It cannot be told here: a variable stands in the way.
    Open(Waits<V>),
    /// One of the types is an error, which is reported already. Nothing
    /// more is reported and nothing is proved.
    Error(Reported),
}

/// Whether a value of one type stands where another is asked. "It fits"
/// and "it fits if a refinement holds of it" are two answers.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Fit<V = NoVar> {
    /// Every value of the type had is one of the type asked, read so.
    Fits(Coercion<V>),
    /// A value of the type had is one of the type asked where each
    /// refinement the coercion asks holds of it: the place that asks
    /// the type owes them.
    Owed(Coercion<V>),
    /// It does not fit.
    No(Mismatch<V>),
    /// It cannot be told here: a variable stands in the way.
    Open(Waits<V>),
    /// One of the types is an error, which is reported already.
    Error(Reported),
}

impl<V> Fit<V> {
    /// Whether every value of the type had is one of the type asked.
    pub const fn fits(&self) -> bool {
        matches!(self, Fit::Fits(_))
    }
}

/// The type two types both fit, with nothing owed by either.
pub(crate) type Join<V = NoVar> = Answer<TyId<V>, V>;

/// Whether two types share no value that says which type it is of.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Apart<V = NoVar> {
    /// They share none.
    Disjoint,
    /// They share one, or one of them may be any type.
    Meet,
    /// It cannot be told here: a variable stands in the way.
    Open(Waits<V>),
    /// One of the types is an error, which is reported already.
    Error(Reported),
}

impl<V> Apart<V> {
    /// Whether the two types share no value: no where they share one or it
    /// cannot be told.
    ///
    /// # Errors
    /// One of the types is an error.
    pub fn disjoint(&self) -> Result<bool, Reported> {
        match self {
            Apart::Disjoint => Ok(true),
            Apart::Meet | Apart::Open(_) => Ok(false),
            Apart::Error(why) => Err(why.clone()),
        }
    }
}

impl<Y, V> Answer<Y, V> {
    /// What shows it holds, or none where it does not hold or cannot be told.
    ///
    /// # Errors
    /// One of the types is an error.
    pub fn found(self) -> Result<Option<Y>, Reported> {
        match self {
            Answer::Yes(yes) => Ok(Some(yes)),
            Answer::No(_) | Answer::Open(_) => Ok(None),
            Answer::Error(why) => Err(why),
        }
    }

    /// Whether it holds: no where it does not hold or cannot be told.
    ///
    /// # Errors
    /// One of the types is an error.
    pub fn holds(&self) -> Result<bool, Reported> {
        match self {
            Answer::Yes(_) => Ok(true),
            Answer::No(_) | Answer::Open(_) => Ok(false),
            Answer::Error(why) => Err(why.clone()),
        }
    }

    fn then<Z>(self, with: impl FnOnce(Y) -> Z) -> Answer<Z, V> {
        match self {
            Answer::Yes(yes) => Answer::Yes(with(yes)),
            Answer::No(why) => Answer::No(why),
            Answer::Open(waits) => Answer::Open(waits),
            Answer::Error(why) => Answer::Error(why),
        }
    }
}

/// How a value is read, where it is.
type How<V> = Answer<Coercion<V>, V>;

/// `inner`, or nothing to do where `inner` does nothing.
fn unless_same<V>(
    inner: Coercion<V>,
    with: impl FnOnce(Box<Coercion<V>>) -> Coercion<V>,
) -> Coercion<V> {
    if inner.is_same() {
        Coercion::SAME
    } else {
        with(Box::new(inner))
    }
}

/// What is done with a record a record takes from, and its type arguments.
type With<'w, V, R> = &'w mut dyn FnMut(TypeIn<'_, V>, &[TyId<V>]) -> R;

/// A type with what its type parameters stand for where it is read.
struct TypeIn<'e, V> {
    ty: TyId<V>,
    env: Option<&'e TypeFrame<'e, V>>,
}

impl<V> Clone for TypeIn<'_, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for TypeIn<'_, V> {}

impl<'e, V> TypeIn<'e, V> {
    const fn part(self, ty: TyId<V>) -> TypeIn<'e, V> {
        TypeIn { ty, env: self.env }
    }
}

/// The relation over the types of one arena.
#[derive(Debug)]
pub struct Relation<'a, V: TyVar = NoVar> {
    types: &'a Types<V>,
    records: Records<'a>,
    /// Whether a value of a type stands where an interface the type provides is asked.
    by_provision: bool,
}

#[expect(
    clippy::expl_impl_clone_on_copy,
    reason = "a derive would ask the variable to be Copy, and the relation holds none"
)]
impl<V: TyVar> Clone for Relation<'_, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V: TyVar> Copy for Relation<'_, V> {}

impl<'a, V: TyVar> Relation<'a, V> {
    /// The relation over `types`, read with what `records` says each
    /// record takes its fields from.
    #[must_use]
    pub(crate) const fn new(types: &'a Types<V>, records: Records<'a>) -> Relation<'a, V> {
        Relation {
            types,
            records,
            by_provision: true,
        }
    }

    /// Whether a value of `have` stands where `want` is asked, and how
    /// it is read there.
    pub fn fit(self, have: TyId<V>, want: TyId<V>) -> Fit<V> {
        let (have, want) = (
            TypeIn {
                ty: have,
                env: None,
            },
            TypeIn {
                ty: want,
                env: None,
            },
        );
        match self.fit_in(have, want) {
            Answer::Yes(how) if how.owes() => Fit::Owed(how),
            Answer::Yes(how) => Fit::Fits(how),
            Answer::No(why) => Fit::No(why),
            Answer::Open(waits) => Fit::Open(waits),
            Answer::Error(why) => Fit::Error(why),
        }
    }

    /// Whether `a` and `b` share no value that says which type it is of.
    /// `none`, an empty list and an empty set say nothing of the type
    /// inside, so two optionals, lists or sets are apart when what they
    /// hold is. Two types of which one fits the other are never apart.
    pub fn apart(self, a: TyId<V>, b: TyId<V>) -> Apart<V> {
        self.apart_in(TypeIn { ty: a, env: None }, TypeIn { ty: b, env: None })
    }

    /// `at`, or what its type parameter stands for where it is read.
    fn look(self, mut at: TypeIn<'_, V>) -> TypeIn<'_, V> {
        while let Some(param) = self.types.ty(at.ty).as_param()
            && let Some((ty, env)) = at.env.and_then(|frame| frame.bound(param))
        {
            at = TypeIn { ty, env };
        }
        at
    }

    fn no<Y>(have: TypeIn<'_, V>, want: TypeIn<'_, V>, why: Why) -> Answer<Y, V> {
        Answer::No(Mismatch {
            have: have.ty,
            want: want.ty,
            why,
        })
    }

    fn fit_in(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> How<V> {
        let (have, want) = (self.look(have), self.look(want));
        let (had, asked) = (self.types.kind(have.ty), self.types.kind(want.ty));
        let same = have.ty == want.ty && have.env.is_none() && want.env.is_none();
        if same && !matches!(had, TyForm::Error(kinds::Error(_))) {
            return Answer::Yes(Coercion::SAME);
        }
        match (had, asked) {
            (TyForm::Error(kinds::Error(why)), _) | (_, TyForm::Error(kinds::Error(why))) => {
                Answer::Error(why.clone())
            }
            (TyForm::Var(kinds::Var(var)), _) => Answer::Open(Waits::new(var, RelSide::Have, want)),
            (_, TyForm::Var(kinds::Var(var))) => Answer::Open(Waits::new(var, RelSide::Want, have)),
            (
                TyForm::Refined(kinds::Refined { of: had, by }),
                TyForm::Refined(kinds::Refined {
                    of: asked,
                    by: as_by,
                }),
            ) if by == as_by => self.fit_in(have.part(*had), want.part(*asked)),
            (TyForm::Sum(kinds::Sum(arms)), _) => {
                let mut each = Vec::new();
                for arm in arms {
                    match self.fit_in(have.part(*arm), want) {
                        Answer::Yes(how) => each.push((*arm, how)),
                        other @ (Answer::No(_) | Answer::Open(_) | Answer::Error(_)) => {
                            return other;
                        }
                    }
                }
                Answer::Yes(Coercion::arms(each.into()))
            }
            // A refinement of the type asked is one of it, with nothing owed.
            (
                TyForm::Refined(kinds::Refined { of: had, by }),
                TyForm::Refined(kinds::Refined {
                    of: asked,
                    by: as_by,
                }),
            ) => {
                let under = self.forget(have, *had, *by, want);
                if matches!(&under, Answer::Yes(how) if !how.owes()) {
                    return under;
                }
                let refine = *as_by;
                let whole = self.fit_in(have, want.part(*asked));
                match (whole, under) {
                    (Answer::No(_), under @ Answer::Yes(_)) => under,
                    (whole, _) => {
                        whole.then(|how| Coercion::wrap(Wrap::Retype(Retype::asked(refine)), how))
                    }
                }
            }
            (_, TyForm::Refined(kinds::Refined { of: asked, by })) => {
                let asked_by = Wrap::Retype(Retype::asked(*by));
                self.fit_in(have, want.part(*asked))
                    .then(|how| Coercion::wrap(asked_by, how))
            }
            // A refined sum that is no arm whole is read arm by arm, as the sum refined.
            (TyForm::Refined(kinds::Refined { of: had, by }), TyForm::Sum(kinds::Sum(arms))) => {
                let under = || self.forget(have, *had, *by, want);
                Self::unowed(self.some_arm(have, want, arms), under)
            }
            (_, TyForm::Sum(kinds::Sum(arms))) => self.some_arm(have, want, arms),
            // A refined value keeps its refinement where the optional holds it whole.
            (
                TyForm::Refined(kinds::Refined { of: had, by }),
                TyForm::Optional(kinds::Optional(asked)),
            ) => {
                let whole = self.fit_in(have, want.part(*asked));
                let whole = whole.then(|how| Coercion::wrap(Wrap::Lift, how));
                Self::unowed(whole, || self.forget(have, *had, *by, want))
            }
            (TyForm::Refined(kinds::Refined { of: had, by }), _) => {
                self.forget(have, *had, *by, want)
            }
            (TyForm::None(_), TyForm::Optional(kinds::Optional(_))) => {
                Answer::Yes(Coercion::ABSENT)
            }
            (TyForm::Optional(kinds::Optional(had)), TyForm::Optional(kinds::Optional(asked))) => {
                self.fit_in(have.part(*had), want.part(*asked))
                    .then(|how| unless_same(how, |how| Coercion::wrap(Wrap::Present, *how)))
            }
            (_, TyForm::Optional(kinds::Optional(asked))) => self
                .fit_in(have, want.part(*asked))
                .then(|how| Coercion::wrap(Wrap::Lift, how)),
            (_, _) => self.plain(have, want),
        }
    }

    /// `whole`, a refined value read into an arm, or `under`, the value
    /// refined read arm by arm, where `whole` does not hold or asks a
    /// refinement and `under` asks none.
    fn unowed(whole: How<V>, under: impl FnOnce() -> How<V>) -> How<V> {
        match whole {
            Answer::No(_) => under(),
            Answer::Yes(whole) if whole.owes() => match under() {
                Answer::Yes(under) if !under.owes() => Answer::Yes(under),
                Answer::Yes(_) | Answer::No(_) | Answer::Open(_) | Answer::Error(_) => {
                    Answer::Yes(whole)
                }
            },
            other @ (Answer::Yes(_) | Answer::Open(_) | Answer::Error(_)) => other,
        }
    }

    /// A value of a refined type, read as one of the type refined.
    fn forget(
        self,
        have: TypeIn<'_, V>,
        had: TyId<V>,
        refine: RefineId,
        want: TypeIn<'_, V>,
    ) -> How<V> {
        self.fit_in(have.part(had), want)
            .then(|how| Coercion::wrap(Wrap::Retype(Retype::forget(refine)), how))
    }

    /// The arm of the sum asked that the type is read as: the arm it
    /// is, before an arm it is read as with no change of the value and
    /// nothing owed, before an arm it is read as another value of or
    /// owes a refinement in. So a value keeps the arm it is. Where no
    /// arm takes it, an arm that waits or is an error is the answer
    /// before a mismatch is.
    fn some_arm(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>, arms: &[TyId<V>]) -> How<V> {
        let mut held = None;
        let mut taken: Option<(u8, TyId<V>, Coercion<V>)> = None;
        for arm in arms {
            match self.fit_in(have, want.part(*arm)) {
                Answer::Yes(how) => {
                    let itself = *arm == have.ty && have.env.is_none() && want.env.is_none();
                    let rank = if itself {
                        0
                    } else if how.changes_value() || how.owes() {
                        2
                    } else {
                        1
                    };
                    if taken.as_ref().is_none_or(|(best, ..)| rank < *best) {
                        taken = Some((rank, *arm, how));
                    }
                }
                Answer::No(_) => {}
                other @ (Answer::Open(_) | Answer::Error(_)) => {
                    held.get_or_insert(other);
                }
            }
        }
        match (taken, held) {
            (Some((0, arm, how)), _) | (Some((_, arm, how)), None) => {
                Answer::Yes(Coercion::wrap(Wrap::Inject(arm), how))
            }
            // An arm not yet known may be the arm the value is.
            (Some(_) | None, Some(held)) => held,
            (None, None) => Self::no(have, want, Why::NoArm),
        }
    }

    /// A value of the enum `had` with the type arguments `args`, of the
    /// variants `held`: within the same enum of as many variants or more,
    /// or, where none of its variants carries fields, the name of its variant.
    fn enumerated(
        self,
        have: TypeIn<'_, V>,
        want: TypeIn<'_, V>,
        (had, args, held): (EnumId, &[TyId<V>], &EnumHeld),
    ) -> How<V> {
        let no = |why| Self::no(have, want, why);
        let asked = self.types.kind(want.ty);
        if let TyForm::Ref(RefTy::Name(NameTarget::Any)) = asked {
            return if self
                .records
                .layouts
                .carries_any(self.records.sigs.symbols, had)
            {
                no(Why::CarriesFields)
            } else {
                Answer::Yes(Coercion::VARIANT)
            };
        }
        let TyForm::Enum(kinds::Enum {
            of: asked,
            args: as_args,
            held: as_held,
        }) = asked
        else {
            return no(Why::Other);
        };
        if had != *asked {
            return no(Why::Other);
        }
        if !held.within(as_held) {
            return no(Why::Variants);
        }
        let fit = self.args(have, args, want, as_args);
        if held == as_held {
            fit
        } else {
            fit.then(|how| Coercion::wrap(Wrap::Retype(Retype::WIDEN), how))
        }
    }

    /// A value where an interface, or a meet of them, is asked: one of an
    /// interface that is or includes each, or of a type that provides each,
    /// read through the one provision of the type that states each.
    fn provided(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> How<V> {
        let wanted = self.types.arms(want.ty);
        // An interface's value is read as itself.
        if self.types.kind(have.ty).is_met() {
            for arm in &wanted {
                match self.read_as(have, want.part(*arm)) {
                    Answer::Yes(()) => {}
                    other => return other.then(|()| Coercion::SAME),
                }
            }
            return Answer::Yes(Coercion::SAME);
        }
        if !self.by_provision {
            return Self::no(have, want, Why::NotProvided);
        }
        let mut each = Vec::new();
        for arm in &wanted {
            match self.provision(have, want.part(*arm)) {
                Answer::Yes(found) => each.extend(found),
                other => return other.then(|_| Coercion::SAME),
            }
        }
        Answer::Yes(Coercion::Provides(Provisions::new(each)))
    }

    /// Whether a value of the interface or the meet `have` is one of the
    /// one interface `want`: it is it at the same arguments, or includes it.
    fn read_as(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> Answer<(), V> {
        let no = || Self::no(have, want, Why::NotProvided);
        let Some((asked, as_args)) = self.types.kind(want.ty).as_interface() else {
            return no();
        };
        let had = self.types.kind(have.ty);
        // An interface's value is read as itself, so its arguments are one type each. A
        // type is never one with an interface it provides, and a provision may name in its
        // own arguments the type that states it.
        let alike = Relation {
            by_provision: false,
            ..self
        };
        if let Some((had, args)) = had.as_interface() {
            if had == asked {
                return match alike.args(have, args, want, as_args) {
                    Answer::Yes(how) if how.is_same() => Answer::Yes(()),
                    Answer::Yes(_) => no(),
                    other => other.then(|_| ()),
                };
            }
            // An include names its interface at the wider one's arguments.
            let through = self.supers(have.env, had, args, asked, &mut |taken, given| {
                alike.args(taken, given, want, as_args)
            });
            return match through {
                Some(Answer::Yes(how)) if how.is_same() => Answer::Yes(()),
                Some(Answer::Yes(_) | Answer::No(_)) | None => no(),
                Some(other) => other.then(|_| ()),
            };
        }
        if !had.is_met() {
            return no();
        }
        let any =
            (self.types.arms(have.ty).into_iter()).map(|arm| self.read_as(have.part(arm), want));
        any.into_iter()
            .find(|one| !matches!(one, Answer::No(_)))
            .unwrap_or_else(no)
    }

    /// The one provision of the type `have` that states the interface
    /// `want` at its arguments, with the one it states of each interface
    /// `want` includes: two that would both answer are refused.
    fn provision(
        self,
        have: TypeIn<'_, V>,
        want: TypeIn<'_, V>,
    ) -> Answer<Vec<(InterfaceId, ProvisionId)>, V> {
        let no = |why| Self::no(have, want, why);
        let Some((asked, as_args)) = self.types.kind(want.ty).as_interface() else {
            return no(Why::NotProvided);
        };
        let found = self.provided_in(have);
        let mut fits = Vec::new();
        for one in found.iter().filter(|one| one.of == asked) {
            let frame = TypeFrame {
                params: &one.params,
                args: &one.args,
                outer: None,
            };
            let stated = TypeIn {
                ty: one.interface,
                env: Some(&frame),
            };
            match self.read_as(stated, want) {
                Answer::Yes(()) => fits.push(one.by),
                Answer::No(_) => {}
                other => return other.then(|()| Vec::new()),
            }
        }
        let by = match one(fits) {
            Ok(Some(by)) => by,
            Ok(None) => return no(Why::NotProvided),
            Err((first, second)) => return no(Why::Provisions(first, second)),
        };
        let mut each = vec![(asked, by)];
        let Some(ops) = self.records.laid(asked) else {
            return Answer::Yes(each);
        };
        let symbols = self.records.sigs.symbols;
        let mut included: Vec<InterfaceId> = (ops.members().iter())
            .map(|op| symbols.owner(op.member))
            .filter(|of| *of != asked)
            .collect();
        included.sort_unstable();
        included.dedup();
        for of in included {
            // The provision that states the include at the arguments `want` gives it.
            let at_args = |stated: &&ProvidedBy<V>| {
                let frame = TypeFrame {
                    params: &stated.params,
                    args: &stated.args,
                    outer: None,
                };
                let stated = TypeIn {
                    ty: stated.interface,
                    env: Some(&frame),
                };
                self.supers(want.env, asked, as_args, of, &mut |taken, _| {
                    self.read_as(stated, taken).holds()
                })
                .unwrap_or(Ok(true))
            };
            let mut stated = Vec::new();
            for one in found.iter().filter(|one| one.of == of) {
                match at_args(&one) {
                    Ok(true) => stated.push(one),
                    Ok(false) => {}
                    Err(why) => return Answer::Error(why),
                }
            }
            match one(stated) {
                Ok(Some(stated)) => each.push((of, stated.by)),
                // Its provision's own line says the type does not provide it.
                Ok(None) => {}
                Err((first, second)) => return no(Why::Provisions(first.by, second.by)),
            }
        }
        Answer::Yes(each)
    }

    /// Each provision a value of `have` reads: each its type's constructor
    /// states whose provider `have` is a value of, with what the
    /// provider's type parameters stand for there. Every reader that asks
    /// which provision a value reads starts from this one walk.
    #[must_use]
    pub fn provisions_of(self, have: TyId<V>) -> Vec<ProvidedBy<V>> {
        self.provided_in(TypeIn {
            ty: have,
            env: None,
        })
    }

    fn provided_in(self, have: TypeIn<'_, V>) -> Vec<ProvidedBy<V>> {
        let Some(head) = ProviderHead::of(self.types.kind(have.ty)) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for by in self.records.shapes.provisions(head) {
            let Ok(sig) = self.records.sigs.of(by) else {
                continue;
            };
            let interface = V::lift(self.types, sig.interface);
            let Some((of, _)) = self.types.kind(interface).as_interface() else {
                continue;
            };
            let mut binds = Vec::new();
            if !self.bind(V::lift(self.types, sig.provider), have, &mut binds) {
                continue;
            }
            let (params, args) = binds.into_iter().unzip();
            found.push(ProvidedBy {
                by,
                of,
                params,
                args,
                interface,
            });
        }
        found
    }

    /// Whether `have` is a value of `pattern`, a provider's type over its
    /// own type parameters, with what each parameter stands for put in
    /// `binds`.
    fn bind(
        self,
        pattern: TyId<V>,
        have: TypeIn<'_, V>,
        binds: &mut Vec<(TypeParamId, TyId<V>)>,
    ) -> bool {
        let have = self.look(have);
        let (stated, had) = (self.types.kind(pattern), self.types.kind(have.ty));
        let each =
            |binds: &mut Vec<(TypeParamId, TyId<V>)>, stated: &[TyId<V>], had: &[TyId<V>]| {
                stated.len() == had.len()
                    && stated
                        .iter()
                        .zip(had)
                        .all(|(stated, had)| self.bind(*stated, have.part(*had), binds))
            };
        match (stated, had) {
            (TyForm::Param(kinds::Param::Given(param)), _) => {
                match binds.iter().find(|(one, _)| one == param) {
                    Some((_, bound)) => *bound == have.ty && have.env.is_none(),
                    None if have.env.is_none() => {
                        binds.push((*param, have.ty));
                        true
                    }
                    None => false,
                }
            }
            (
                TyForm::Record(kinds::RecordOf { of, args: stated }),
                TyForm::Record(kinds::RecordOf {
                    of: had_of,
                    args: had,
                }),
            ) => of == had_of && each(binds, stated, had),
            (
                TyForm::Enum(kinds::Enum {
                    of,
                    args: stated,
                    held: _,
                }),
                TyForm::Enum(kinds::Enum {
                    of: had_of,
                    args: had,
                    held: _,
                }),
            ) => of == had_of && each(binds, stated, had),
            (TyForm::Listed(stated), TyForm::Listed(had)) if stated.kind == had.kind => {
                self.bind(stated.of, have.part(had.of), binds)
            }
            (TyForm::Optional(kinds::Optional(stated)), TyForm::Optional(kinds::Optional(had))) => {
                self.bind(*stated, have.part(*had), binds)
            }
            (
                TyForm::Map(kinds::Map { key, value }),
                TyForm::Map(kinds::Map {
                    key: had_key,
                    value: had_value,
                }),
            ) => {
                self.bind(*key, have.part(*had_key), binds)
                    && self.bind(*value, have.part(*had_value), binds)
            }
            (TyForm::Tuple(kinds::Tuple(stated)), TyForm::Tuple(kinds::Tuple(had)))
                if stated.len() == had.len() =>
            {
                each(binds, stated, had)
            }
            _ => pattern == have.ty && have.env.is_none(),
        }
    }

    /// The forms no rule above reads: each fits its own form alone.
    fn plain(self, have: TypeIn<'_, V>, want: TypeIn<'_, V>) -> How<V> {
        let asked = self.types.kind(want.ty);
        let no = |why| Self::no(have, want, why);
        if matches!(asked, TyForm::Met(_)) {
            return self.provided(have, want);
        }
        let same_if = |same: bool| {
            if same {
                Answer::Yes(Coercion::SAME)
            } else {
                no(Why::Other)
            }
        };
        let each = |had: &TyId<V>, asked: &TyId<V>| {
            self.fit_in(have.part(*had), want.part(*asked))
                .then(|how| unless_same(how, Coercion::element))
        };
        match self.types.kind(have.ty) {
            TyForm::Base(kinds::BaseOf(had)) => {
                let TyForm::Base(kinds::BaseOf(asked)) = asked else {
                    return no(Why::Other);
                };
                match base_fit(*had, *asked) {
                    Ok(how) => Answer::Yes(how),
                    Err(why) => no(why),
                }
            }
            TyForm::Quantity(kinds::QuantityOf(had)) => {
                same_if(matches!(asked, TyForm::Quantity(kinds::QuantityOf(asked)) if had == asked))
            }
            TyForm::Opaque(kinds::OpaqueTy(had)) => {
                same_if(matches!(asked, TyForm::Opaque(kinds::OpaqueTy(asked)) if had == asked))
            }
            TyForm::Record(kinds::RecordOf { of: had, args }) => {
                self.record(have, *had, args, want)
            }
            TyForm::Enum(kinds::Enum {
                of: had,
                args,
                held,
            }) => self.enumerated(have, want, (*had, args, held)),
            TyForm::Arm(kinds::ArmOf(had)) => {
                same_if(matches!(asked, TyForm::Arm(kinds::ArmOf(asked)) if had == asked))
            }
            TyForm::None(_) => same_if(matches!(asked, TyForm::None(_))),
            TyForm::Optional(kinds::Optional(_)) => no(Why::MayBeNone),
            TyForm::Listed(had) => {
                let TyForm::Listed(asked) = asked else {
                    return no(Why::Other);
                };
                if had.kind == asked.kind {
                    each(&had.of, &asked.of)
                } else if had.kind.is_set() {
                    no(Why::SetForList)
                } else {
                    no(Why::ListForSet)
                }
            }
            TyForm::Map(kinds::Map { key, value }) => {
                let TyForm::Map(kinds::Map {
                    key: as_key,
                    value: as_value,
                }) = asked
                else {
                    return no(Why::Other);
                };
                let key = self.fit_in(have.part(*key), want.part(*as_key));
                let value = self.fit_in(have.part(*value), want.part(*as_value));
                match (key, value) {
                    (Answer::Yes(key), Answer::Yes(value)) if key.is_same() && value.is_same() => {
                        Answer::Yes(Coercion::SAME)
                    }
                    (Answer::Yes(key), Answer::Yes(value)) => {
                        Answer::Yes(Coercion::pair(key, value))
                    }
                    (Answer::Yes(_), other) | (other, _) => other,
                }
            }
            TyForm::Tuple(kinds::Tuple(had)) => self.tuple(have, had, want, asked),
            TyForm::Param(had) => same_if(matches!(asked, TyForm::Param(asked) if had == asked)),
            TyForm::Ref(had) => self.reference(have, had, want),
            // A value of an interface stands nowhere its providers are asked,
            // and a rule above takes each of the others.
            TyForm::Met(_)
            | TyForm::Sum(kinds::Sum(_))
            | TyForm::Refined(_)
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_)) => no(Why::Other),
        }
    }

    /// Element-wise structural fit between two tuple types of matching arity.
    fn tuple(
        self,
        have: TypeIn<'_, V>,
        had: &[TyId<V>],
        want: TypeIn<'_, V>,
        asked: &TyForm<V>,
    ) -> How<V> {
        let TyForm::Tuple(kinds::Tuple(asked)) = asked else {
            return Self::no(have, want, Why::Other);
        };
        if had.len() != asked.len() {
            return Self::no(have, want, Why::Other);
        }
        let mut steps = Vec::with_capacity(had.len());
        for (h, a) in had.iter().zip(asked.iter()) {
            match self.fit_in(have.part(*h), want.part(*a)) {
                Answer::Yes(how) => steps.push(how),
                other @ (Answer::No(_) | Answer::Open(_) | Answer::Error(_)) => {
                    return other;
                }
            }
        }
        if steps.iter().all(Coercion::is_same) {
            Answer::Yes(Coercion::SAME)
        } else {
            Answer::Yes(Coercion::tuple(steps.into()))
        }
    }

    /// The type arguments of one record or enum against the same one's.
    fn args(
        self,
        have: TypeIn<'_, V>,
        had: &[TyId<V>],
        want: TypeIn<'_, V>,
        asked: &[TyId<V>],
    ) -> How<V> {
        if had.len() != asked.len() {
            return Self::no(have, want, Why::Other);
        }
        let mut each = Vec::new();
        for (had, asked) in had.iter().zip(asked) {
            match self.fit_in(have.part(*had), want.part(*asked)) {
                Answer::Yes(how) => each.push(how),
                other @ (Answer::No(_) | Answer::Open(_) | Answer::Error(_)) => return other,
            }
        }
        if each.iter().all(Coercion::is_same) {
            Answer::Yes(Coercion::SAME)
        } else {
            Answer::Yes(Coercion::args(each.into()))
        }
    }

    fn record(
        self,
        have: TypeIn<'_, V>,
        had: RecordId,
        args: &[TyId<V>],
        want: TypeIn<'_, V>,
    ) -> How<V> {
        let TyForm::Record(kinds::RecordOf {
            of: asked,
            args: as_args,
        }) = self.types.kind(want.ty)
        else {
            return Self::no(have, want, Why::Other);
        };
        if had == *asked {
            return self.args(have, args, want, as_args);
        }
        let through = self.supers(have.env, had, args, *asked, &mut |taken, given| {
            self.args(taken, given, want, as_args)
        });
        match through {
            Some(fit) => fit.then(|how| Coercion::upcast(*asked, how)),
            None => Self::no(have, want, Why::NotTaken),
        }
    }

    /// What `with` gives for the record or the interface `to` as `of`
    /// takes from it, directly or through others: `to` with the type
    /// arguments `of`'s spreads or includes give it, where they are read.
    fn supers<H: Headed, R>(
        self,
        env: Option<&TypeFrame<'_, V>>,
        of: H,
        args: &[TyId<V>],
        to: H,
        with: With<'_, V, R>,
    ) -> Option<R> {
        let laid = self.records.laid(of)?;
        let written = |node| self.records.sigs.spread(node);
        laid.taken(to).find_map(|taken| {
            let Arrived::Holder(frames) = self.types.reach(written, (of, args), &taken.through)
            else {
                return None;
            };
            let read = |ty, frame: &TypeFrame<'_, V>| {
                let taken = TypeIn {
                    ty,
                    env: Some(frame),
                };
                with(taken, frames.given())
            };
            frames.framed(self.records.sigs.symbols, env, read)
        })
    }

    /// Whether the record `of` is `to` or takes its fields from it.
    fn takes(self, of: RecordId, to: RecordId) -> bool {
        of == to || self.records.layouts.takes(of, to)
    }

    /// Whether `a` and `b` are one type: each fits the other with
    /// nothing owed. A variable or an error in either is the answer.
    fn one_type(self, a: TypeIn<'_, V>, b: TypeIn<'_, V>, differ: How<V>) -> How<V> {
        match (self.fit_in(a, b), self.fit_in(b, a)) {
            (Answer::Error(why), _) | (_, Answer::Error(why)) => Answer::Error(why),
            (Answer::Open(waits), _) => Answer::Open(waits),
            (_, Answer::Open(waits)) => Answer::Open(waits.flipped()),
            (Answer::Yes(there), Answer::Yes(back)) if !there.owes() && !back.owes() => {
                Answer::Yes(Coercion::SAME)
            }
            (Answer::Yes(_) | Answer::No(_), Answer::Yes(_) | Answer::No(_)) => differ,
        }
    }

    /// A template fits one whose record has a field for each of its holes.
    fn holes_fit(
        self,
        have: TypeIn<'_, V>,
        want: TypeIn<'_, V>,
        (asked, had): (TyId<V>, TyId<V>),
    ) -> How<V> {
        match self.fit_in(want.part(asked), have.part(had)) {
            Answer::Yes(how) if how.is_same() => Answer::Yes(how),
            Answer::Yes(how) if how.owes() => Self::no(have, want, Why::Reference),
            Answer::Yes(_) => {
                Answer::Yes(Coercion::wrap(Wrap::Retype(Retype::WIDEN), Coercion::SAME))
            }
            Answer::No(_) => Self::no(have, want, Why::Reference),
            Answer::Open(waits) => Answer::Open(waits.flipped()),
            Answer::Error(why) => Answer::Error(why),
        }
    }

    /// A name of declared values, each of the plain record asked, read as that record.
    fn named_record(self, had: &RefTy<V>, want: TyId<V>) -> Option<How<V>> {
        let (
            RefTy::Name(NameTarget::Values(named)),
            TyForm::Record(kinds::RecordOf { of: asked, args }),
        ) = (had, self.types.kind(want))
        else {
            return None;
        };
        (args.is_empty() && named.iter().all(|of| self.takes(*of, *asked))).then_some(Answer::Yes(
            Coercion::Named(coercion::NameRead { to: *asked }),
        ))
    }

    fn reference(self, have: TypeIn<'_, V>, had: &RefTy<V>, want: TypeIn<'_, V>) -> How<V> {
        let no = || Self::no(have, want, Why::Reference);
        if let Some(named) = self.named_record(had, want.ty) {
            return named;
        }
        let TyForm::Ref(asked) = self.types.kind(want.ty) else {
            return Self::no(have, want, Why::Other);
        };
        // A name of the nodes asked is read as it is, and one of fewer as one of more.
        let wider = || Answer::Yes(Coercion::wrap(Wrap::Retype(Retype::WIDEN), Coercion::SAME));
        let same = || {
            if had == asked {
                Answer::Yes(Coercion::SAME)
            } else {
                wider()
            }
        };
        let held = |holds: bool| if holds { same() } else { no() };
        match had {
            RefTy::Name(named) => match (asked, named) {
                (RefTy::Name(NameTarget::Any), _) => same(),
                (RefTy::Name(NameTarget::Values(to)), NameTarget::Values(of)) => {
                    held(of.iter().all(|of| to.iter().any(|to| self.takes(*of, *to))))
                }
                // A record's declared value is a const.
                (RefTy::Kind(kinds), NameTarget::Values(_)) => {
                    held(kinds.contains(&NodeKind::Const))
                }
                (RefTy::Name(NameTarget::Values(_)) | RefTy::Kind(_), NameTarget::Any)
                | (
                    RefTy::Member(_)
                    | RefTy::Type(_)
                    | RefTy::Template(_)
                    | RefTy::Condition
                    | RefTy::Check,
                    NameTarget::Any | NameTarget::Values(_),
                ) => no(),
            },
            RefTy::Kind(kinds) => match asked {
                RefTy::Name(NameTarget::Any) => same(),
                RefTy::Kind(among) => held(kinds.iter().all(|kind| among.contains(kind))),
                RefTy::Name(NameTarget::Values(_))
                | RefTy::Member(_)
                | RefTy::Type(_)
                | RefTy::Template(_)
                | RefTy::Condition
                | RefTy::Check => no(),
            },
            RefTy::Member(field) => match asked {
                RefTy::Name(NameTarget::Any) => same(),
                RefTy::Member(other) => held(field == other),
                RefTy::Name(NameTarget::Values(_))
                | RefTy::Kind(_)
                | RefTy::Type(_)
                | RefTy::Template(_)
                | RefTy::Condition
                | RefTy::Check => no(),
            },
            RefTy::Type(of) => match (asked, of) {
                (RefTy::Type(TypeOf::Any), _) => same(),
                (RefTy::Type(TypeOf::Is(asked)), TypeOf::Is(had)) => {
                    self.one_type(have.part(*had), want.part(*asked), no())
                }
                (RefTy::Type(TypeOf::Is(_)), TypeOf::Any)
                | (
                    RefTy::Name(_)
                    | RefTy::Kind(_)
                    | RefTy::Member(_)
                    | RefTy::Template(_)
                    | RefTy::Condition
                    | RefTy::Check,
                    TypeOf::Any | TypeOf::Is(_),
                ) => no(),
            },
            RefTy::Template(holes) => match (asked, holes) {
                (RefTy::Template(Holes::Stated), _) => same(),
                (RefTy::Template(Holes::Of(asked)), Holes::Of(had)) => {
                    self.holes_fit(have, want, (*asked, *had))
                }
                (RefTy::Template(Holes::Of(_)), Holes::Stated)
                | (
                    RefTy::Name(_)
                    | RefTy::Kind(_)
                    | RefTy::Member(_)
                    | RefTy::Type(_)
                    | RefTy::Condition
                    | RefTy::Check,
                    Holes::Stated | Holes::Of(_),
                ) => no(),
            },
            RefTy::Condition | RefTy::Check => held(matches!(
                (had, asked),
                (RefTy::Condition, RefTy::Condition) | (RefTy::Check, RefTy::Check)
            )),
        }
    }

    fn apart_in(self, a: TypeIn<'_, V>, b: TypeIn<'_, V>) -> Apart<V> {
        let (a, b) = (self.look(a), self.look(b));
        match (self.fit_in(a, b), self.fit_in(b, a)) {
            (Answer::Error(why), _) | (_, Answer::Error(why)) => return Apart::Error(why),
            (Answer::Yes(_), _) | (_, Answer::Yes(_)) => return Apart::Meet,
            (Answer::No(_) | Answer::Open(_), Answer::No(_) | Answer::Open(_)) => {}
        }
        let all = |arms: &[TyId<V>], of: TypeIn<'_, V>, other: TypeIn<'_, V>| {
            let mut held = Apart::Disjoint;
            for arm in arms {
                match self.apart_in(of.part(*arm), other) {
                    Apart::Disjoint => {}
                    Apart::Meet => return Apart::Meet,
                    other @ (Apart::Open(_) | Apart::Error(_)) => held = other,
                }
            }
            held
        };
        match (self.types.kind(a.ty), self.types.kind(b.ty)) {
            (TyForm::Error(kinds::Error(why)), _) | (_, TyForm::Error(kinds::Error(why))) => {
                Apart::Error(why.clone())
            }
            (TyForm::Var(kinds::Var(var)), _) => Apart::Open(Waits::new(var, RelSide::Have, b)),
            (_, TyForm::Var(kinds::Var(var))) => Apart::Open(Waits::new(var, RelSide::Want, a)),
            (TyForm::Sum(kinds::Sum(arms)), _) => all(arms, a, b),
            (_, TyForm::Sum(kinds::Sum(arms))) => all(arms, b, a),
            (TyForm::Refined(kinds::Refined { of, by: _ }), _) => self.apart_in(a.part(*of), b),
            (_, TyForm::Refined(kinds::Refined { of, by: _ })) => self.apart_in(a, b.part(*of)),
            // A type parameter may be any type.
            (TyForm::Param(_), _) | (_, TyForm::Param(_)) => Apart::Meet,
            (TyForm::Optional(kinds::Optional(x)), TyForm::Optional(kinds::Optional(y))) => {
                self.apart_in(a.part(*x), b.part(*y))
            }
            (TyForm::Optional(kinds::Optional(x)), _) => self.apart_in(a.part(*x), b),
            (_, TyForm::Optional(kinds::Optional(y))) => self.apart_in(a, b.part(*y)),
            (_, _) => self.apart_plain(a, b),
        }
    }

    /// Two types of the forms that hold values of their own form alone:
    /// apart unless they are of one form and what they hold meets.
    fn apart_plain(self, a: TypeIn<'_, V>, b: TypeIn<'_, V>) -> Apart<V> {
        let other = self.types.kind(b.ty);
        if matches!(other, TyForm::Met(_)) {
            return Apart::Meet;
        }
        match self.types.kind(a.ty) {
            // A text and a path share the values written out.
            TyForm::Base(kinds::BaseOf(x)) => {
                let TyForm::Base(kinds::BaseOf(y)) = other else {
                    return Apart::Disjoint;
                };
                if x.written() && y.written() {
                    Apart::Meet
                } else {
                    Apart::Disjoint
                }
            }
            TyForm::Listed(x) => {
                let TyForm::Listed(y) = other else {
                    return Apart::Disjoint;
                };
                if x.kind != y.kind {
                    return Apart::Disjoint;
                }
                self.apart_in(a.part(x.of), b.part(y.of))
            }
            TyForm::Map(kinds::Map { key: xk, value: xv }) => {
                let TyForm::Map(kinds::Map { key: yk, value: yv }) = other else {
                    return Apart::Disjoint;
                };
                self.any_apart(a, &[*xk, *xv], b, &[*yk, *yv])
            }
            TyForm::Tuple(kinds::Tuple(xs)) => {
                let TyForm::Tuple(kinds::Tuple(ys)) = other else {
                    return Apart::Disjoint;
                };
                if xs.len() != ys.len() {
                    return Apart::Disjoint;
                }
                self.any_apart(a, xs, b, ys)
            }
            TyForm::Record(kinds::RecordOf { of: x, args: xs }) => {
                let TyForm::Record(kinds::RecordOf { of: y, args: ys }) = other else {
                    return Apart::Disjoint;
                };
                self.records(a, (*x, xs), b, (*y, ys))
            }
            TyForm::Enum(kinds::Enum {
                of: x,
                args: xs,
                held,
            }) => {
                let TyForm::Enum(kinds::Enum {
                    of: y,
                    args: ys,
                    held: among,
                }) = other
                else {
                    return Apart::Disjoint;
                };
                self.enums(a, (*x, xs, held), b, (*y, ys, among))
            }
            // A name is no value of a type of data: only the name of a
            // record's declared value is read as one, and then it fits.
            TyForm::Ref(x) => {
                let TyForm::Ref(y) = other else {
                    return Apart::Disjoint;
                };
                self.refs_apart(a, x, b, y)
            }
            // The first four are each one type, which fits itself. A
            // rule before this takes each of the others.
            TyForm::Quantity(kinds::QuantityOf(_))
            | TyForm::Opaque(kinds::OpaqueTy(_))
            | TyForm::Arm(kinds::ArmOf(_))
            | TyForm::None(_)
            | TyForm::Optional(kinds::Optional(_))
            | TyForm::Sum(kinds::Sum(_))
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_)) => Apart::Disjoint,
            // A value of an interface may be of any type that provides it.
            TyForm::Met(_) => Apart::Meet,
        }
    }

    /// Whether two types of the design's own nodes name no node in common.
    fn refs_apart(
        self,
        a: TypeIn<'_, V>,
        x: &RefTy<V>,
        b: TypeIn<'_, V>,
        y: &RefTy<V>,
    ) -> Apart<V> {
        let meet_if = |meets: bool| if meets { Apart::Meet } else { Apart::Disjoint };
        let related = |of: RecordId, to: RecordId| self.takes(of, to) || self.takes(to, of);
        let of_kind = |named: &NameTarget, kinds: &[NodeKind]| match named {
            NameTarget::Any => Apart::Meet,
            NameTarget::Values(_) => meet_if(kinds.contains(&NodeKind::Const)),
        };
        match x {
            RefTy::Name(named) => match y {
                RefTy::Name(other) => match (named, other) {
                    (NameTarget::Any, NameTarget::Any | NameTarget::Values(_))
                    | (NameTarget::Values(_), NameTarget::Any) => Apart::Meet,
                    (NameTarget::Values(xs), NameTarget::Values(ys)) => {
                        meet_if(xs.iter().any(|x| ys.iter().any(|y| related(*x, *y))))
                    }
                },
                RefTy::Kind(kinds) => of_kind(named, kinds),
                RefTy::Member(_) => meet_if(matches!(named, NameTarget::Any)),
                RefTy::Type(_) | RefTy::Template(_) | RefTy::Condition | RefTy::Check => {
                    Apart::Disjoint
                }
            },
            RefTy::Kind(kinds) => match y {
                RefTy::Name(named) => of_kind(named, kinds),
                RefTy::Kind(others) => meet_if(kinds.iter().any(|kind| others.contains(kind))),
                RefTy::Member(_) => Apart::Meet,
                RefTy::Type(_) | RefTy::Template(_) | RefTy::Condition | RefTy::Check => {
                    Apart::Disjoint
                }
            },
            RefTy::Member(field) => match y {
                RefTy::Name(named) => meet_if(matches!(named, NameTarget::Any)),
                RefTy::Kind(_) => Apart::Meet,
                RefTy::Member(other) => meet_if(field == other),
                RefTy::Type(_) | RefTy::Template(_) | RefTy::Condition | RefTy::Check => {
                    Apart::Disjoint
                }
            },
            RefTy::Type(of) => match y {
                RefTy::Type(other) => match (of, other) {
                    (TypeOf::Any, TypeOf::Any | TypeOf::Is(_)) | (TypeOf::Is(_), TypeOf::Any) => {
                        Apart::Meet
                    }
                    // Two types written out are one value where they are one type,
                    // which fits. A type parameter may be the other type.
                    (TypeOf::Is(x), TypeOf::Is(y)) => {
                        let (x, y) = (self.look(a.part(*x)), self.look(b.part(*y)));
                        let param =
                            |at: TypeIn<'_, V>| matches!(self.types.kind(at.ty), TyForm::Param(_));
                        if let TyForm::Var(kinds::Var(var)) = self.types.kind(x.ty) {
                            Apart::Open(Waits::new(var, RelSide::Have, y))
                        } else if let TyForm::Var(kinds::Var(var)) = self.types.kind(y.ty) {
                            Apart::Open(Waits::new(var, RelSide::Want, x))
                        } else {
                            meet_if(param(x) || param(y))
                        }
                    }
                },
                RefTy::Name(_)
                | RefTy::Kind(_)
                | RefTy::Member(_)
                | RefTy::Template(_)
                | RefTy::Condition
                | RefTy::Check => Apart::Disjoint,
            },
            RefTy::Template(_) => match y {
                RefTy::Template(_) => Apart::Meet,
                RefTy::Name(_)
                | RefTy::Kind(_)
                | RefTy::Member(_)
                | RefTy::Type(_)
                | RefTy::Condition
                | RefTy::Check => Apart::Disjoint,
            },
            RefTy::Condition => match y {
                RefTy::Condition => Apart::Meet,
                RefTy::Name(_)
                | RefTy::Kind(_)
                | RefTy::Member(_)
                | RefTy::Type(_)
                | RefTy::Template(_)
                | RefTy::Check => Apart::Disjoint,
            },
            RefTy::Check => match y {
                RefTy::Check => Apart::Meet,
                RefTy::Name(_)
                | RefTy::Kind(_)
                | RefTy::Member(_)
                | RefTy::Type(_)
                | RefTy::Template(_)
                | RefTy::Condition => Apart::Disjoint,
            },
        }
    }

    /// Apart where any two types at one place are.
    fn any_apart(
        self,
        a: TypeIn<'_, V>,
        xs: &[TyId<V>],
        b: TypeIn<'_, V>,
        ys: &[TyId<V>],
    ) -> Apart<V> {
        let mut held = Apart::Meet;
        for (x, y) in xs.iter().zip(ys) {
            match self.apart_in(a.part(*x), b.part(*y)) {
                Apart::Disjoint => return Apart::Disjoint,
                Apart::Meet => {}
                other @ (Apart::Open(_) | Apart::Error(_)) => held = other,
            }
        }
        held
    }

    /// Two records share a value where they are one record, or one takes
    /// its fields from the other, and no two type arguments are apart.
    fn records(
        self,
        a: TypeIn<'_, V>,
        (x, xs): (RecordId, &[TyId<V>]),
        b: TypeIn<'_, V>,
        (y, ys): (RecordId, &[TyId<V>]),
    ) -> Apart<V> {
        if x == y {
            return self.any_apart(a, xs, b, ys);
        }
        let down = self.supers(a.env, x, xs, y, &mut |taken, given| {
            self.any_apart(taken, given, b, ys)
        });
        let up = || {
            self.supers(b.env, y, ys, x, &mut |taken, given| {
                self.any_apart(taken, given, a, xs)
            })
        };
        down.or_else(up).unwrap_or(Apart::Disjoint)
    }

    fn enums(
        self,
        a: TypeIn<'_, V>,
        (x, xs, held): (EnumId, &[TyId<V>], &EnumHeld),
        b: TypeIn<'_, V>,
        (y, ys, among): (EnumId, &[TyId<V>], &EnumHeld),
    ) -> Apart<V> {
        if x != y || !held.shares(among) {
            return Apart::Disjoint;
        }
        self.any_apart(a, xs, b, ys)
    }
}

impl Records<'_> {
    /// The type `a` and `b` both fit with nothing owed, built of what
    /// they are built of: the one the other fits, or the same form over
    /// what their parts both fit. A refinement only one of them has is
    /// left behind, so the join of `T` and `T where P` is `T`. It makes
    /// a sum only of two sums, so two types with no such type are a mismatch. The join
    /// of `a` and `b` is the join of `b` and `a`.
    pub fn join<V: TyVar>(self, types: &mut Types<V>, a: TyId<V>, b: TyId<V>) -> Join<V> {
        let (fit, back) = {
            let relation = Relation::new(types, self);
            (relation.fit(a, b), relation.fit(b, a))
        };
        match (fit, back) {
            (Fit::Error(why), _) | (_, Fit::Error(why)) => return Answer::Error(why),
            // Two types that fit each other are one type under two ids.
            (Fit::Fits(_), Fit::Fits(_)) => return Answer::Yes(a.min(b)),
            (Fit::Fits(_), Fit::Owed(_) | Fit::No(_) | Fit::Open(_)) => return Answer::Yes(b),
            (Fit::Owed(_) | Fit::No(_) | Fit::Open(_), Fit::Fits(_)) => return Answer::Yes(a),
            (
                Fit::Owed(_) | Fit::No(_) | Fit::Open(_),
                Fit::Owed(_) | Fit::No(_) | Fit::Open(_),
            ) => {}
        }
        match (types.kind(a).clone(), types.kind(b).clone()) {
            (TyForm::Error(kinds::Error(why)), _) | (_, TyForm::Error(kinds::Error(why))) => {
                Answer::Error(why)
            }
            (TyForm::Var(kinds::Var(var)), _) => {
                let against = TypeIn { ty: b, env: None };
                Answer::Open(Waits::new(&var, RelSide::Have, against))
            }
            (_, TyForm::Var(kinds::Var(var))) => {
                let against = TypeIn { ty: a, env: None };
                Answer::Open(Waits::new(&var, RelSide::Want, against))
            }
            // Neither refinement is the other's, so both are left behind.
            (
                TyForm::Refined(kinds::Refined { of: x, by: _ }),
                TyForm::Refined(kinds::Refined { of: y, by: _ }),
            ) => self.join(types, x, y),
            (TyForm::Refined(kinds::Refined { of: x, by: _ }), _) => self.join(types, x, b),
            (_, TyForm::Refined(kinds::Refined { of: y, by: _ })) => self.join(types, a, y),
            (TyForm::Optional(kinds::Optional(x)), TyForm::Optional(kinds::Optional(y))) => {
                self.join(types, x, y).then_in(types, Types::optional)
            }
            (TyForm::Optional(kinds::Optional(x)), _) => {
                self.join(types, x, b).then_in(types, Types::optional)
            }
            (_, TyForm::Optional(kinds::Optional(y))) => {
                self.join(types, a, y).then_in(types, Types::optional)
            }
            (TyForm::None(_), _) => Answer::Yes(types.optional(b)),
            (_, TyForm::None(_)) => Answer::Yes(types.optional(a)),
            // Two sums that share a value are both read as the sum of the arms of both.
            (TyForm::Sum(kinds::Sum(xs)), TyForm::Sum(kinds::Sum(ys))) => {
                match Relation::new(types, self).apart(a, b) {
                    Apart::Meet => Answer::Yes(types.sum(xs.iter().chain(ys.iter()).copied())),
                    Apart::Disjoint => Answer::No(Mismatch {
                        have: a,
                        want: b,
                        why: Why::NoArm,
                    }),
                    Apart::Open(waits) => Answer::Open(waits),
                    Apart::Error(why) => Answer::Error(why),
                }
            }
            (TyForm::Sum(kinds::Sum(xs)), _) => self.join_arms(types, (a, &xs), b),
            (_, TyForm::Sum(kinds::Sum(ys))) => self.join_arms(types, (b, &ys), a),
            (_, _) => self.join_plain(types, a, b),
        }
    }

    /// The join of the sum `sum` of the arms `arms` and a type `other` that
    /// is no sum and fits none of it: where the two share a value, the sum
    /// with each arm that joins `other` read as that join, and `other` an
    /// arm of its own where none does.
    fn join_arms<V: TyVar>(
        self,
        types: &mut Types<V>,
        (sum, arms): (TyId<V>, &[TyId<V>]),
        other: TyId<V>,
    ) -> Join<V> {
        match Relation::new(types, self).apart(sum, other) {
            Apart::Meet => {}
            Apart::Disjoint => {
                return Answer::No(Mismatch {
                    have: sum,
                    want: other,
                    why: Why::NoArm,
                });
            }
            Apart::Open(waits) => return Answer::Open(waits),
            Apart::Error(why) => return Answer::Error(why),
        }
        let mut joined = Vec::new();
        let mut widened = false;
        for arm in arms {
            match self.join(types, *arm, other) {
                Answer::Yes(both) => {
                    widened = true;
                    joined.push(both);
                }
                Answer::No(_) => joined.push(*arm),
                other @ (Answer::Open(_) | Answer::Error(_)) => return other,
            }
        }
        if !widened {
            joined.push(other);
        }
        Answer::Yes(types.sum(joined))
    }

    /// The join of two types of which neither fits the other: the same
    /// form over what their parts both fit, where they are of one form.
    fn join_plain<V: TyVar>(self, types: &mut Types<V>, a: TyId<V>, b: TyId<V>) -> Join<V> {
        let no = Answer::No(Mismatch {
            have: a,
            want: b,
            why: Why::Other,
        });
        let other = types.kind(b).clone();
        match types.kind(a).clone() {
            TyForm::Listed(x) => {
                let TyForm::Listed(y) = other else {
                    return no;
                };
                if x.kind != y.kind {
                    return no;
                }
                let kind = x.kind;
                self.join(types, x.of, y.of)
                    .then_in(types, |types, of| types.collection(kind, of))
            }
            TyForm::Map(kinds::Map { key: xk, value: xv }) => {
                let TyForm::Map(kinds::Map { key: yk, value: yv }) = other else {
                    return no;
                };
                match self.join(types, xk, yk) {
                    Answer::Yes(key) => self
                        .join(types, xv, yv)
                        .then_in(types, |types, value| types.map(key, value)),
                    other @ (Answer::No(_) | Answer::Open(_) | Answer::Error(_)) => other,
                }
            }
            TyForm::Tuple(kinds::Tuple(xs)) => {
                let TyForm::Tuple(kinds::Tuple(ys)) = other else {
                    return no;
                };
                if xs.len() != ys.len() {
                    return no;
                }
                self.join_all(types, &xs, &ys)
                    .then_in(types, Types::tuple)
            }
            TyForm::Record(kinds::RecordOf { of: x, args: xs }) => {
                let TyForm::Record(kinds::RecordOf { of: y, args: ys }) = other else {
                    return no;
                };
                if x != y || xs.len() != ys.len() {
                    return no;
                }
                self.join_all(types, &xs, &ys)
                    .then_in(types, |types, args| types.record(x, args))
            }
            TyForm::Enum(kinds::Enum { of: x, args: xs, held }) => {
                let TyForm::Enum(kinds::Enum { of: y, args: ys, held: among }) = other else {
                    return no;
                };
                if x != y || xs.len() != ys.len() {
                    return no;
                }
                let symbols = self.sigs.symbols;
                let all = symbols.variants(x).to_vec();
                let (held, among) = (held.variants(x, symbols), among.variants(x, symbols));
                let both: Vec<_> = held.iter().chain(among).copied().collect();
                self.join_all(types, &xs, &ys)
                    .then_in(types, |types, args| types.variants(x, args, both, &all))
            }
            // The first seven join only what they fit or what fits them.
            // A rule before this takes each of the others.
            TyForm::Base(kinds::BaseOf(_))
            | TyForm::Quantity(kinds::QuantityOf(_))
            | TyForm::Opaque(kinds::OpaqueTy(_))
            | TyForm::Arm(kinds::ArmOf(_))
            | TyForm::Sum(kinds::Sum(_))
            | TyForm::Param(_)
            | TyForm::Ref(_)
            | TyForm::None(_)
            | TyForm::Optional(kinds::Optional(_))
            | TyForm::Refined(_)
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_))
            // Two interfaces, or an interface and a type that does not
            // provide it, join to nothing: the design states the type.
            | TyForm::Met(_) => no,
        }
    }

    fn join_all<V: TyVar>(
        self,
        types: &mut Types<V>,
        xs: &[TyId<V>],
        ys: &[TyId<V>],
    ) -> Answer<Vec<TyId<V>>, V> {
        let mut each = Vec::new();
        for (x, y) in xs.iter().zip(ys) {
            match self.join(types, *x, *y) {
                Answer::Yes(joined) => each.push(joined),
                Answer::No(why) => return Answer::No(why),
                Answer::Open(waits) => return Answer::Open(waits),
                Answer::Error(why) => return Answer::Error(why),
            }
        }
        Answer::Yes(each)
    }
}

impl<Y, V: TyVar> Answer<Y, V> {
    fn then_in<Z>(
        self,
        types: &mut Types<V>,
        with: impl FnOnce(&mut Types<V>, Y) -> Z,
    ) -> Answer<Z, V> {
        self.then(|yes| with(types, yes))
    }
}

/// How a value of a base type is read as one of the base type it holds,
/// or why it is not: the walk of `Relation::plain`.
pub(crate) fn base_fit<V>(had: Base, asked: Base) -> Result<Coercion<V>, Why> {
    match had {
        Base::Bool => {
            if asked == Base::Bool {
                Ok(Coercion::SAME)
            } else {
                Err(Why::Other)
            }
        }
        Base::Num(had) => match asked.num() {
            Some(asked) if asked == had => Ok(Coercion::SAME),
            Some(asked) if had.widens_to(asked) => Ok(Coercion::INT_TO_RATIO),
            Some(_) | None => Err(Why::Other),
        },
        Base::Chars(had) => match asked.chars() {
            Some(asked) if asked == had => Ok(Coercion::SAME),
            Some(asked) if asked.is_path() => Err(Why::TextForPath),
            Some(_) | None => Err(Why::Other),
        },
    }
}

/// `Coercion`'s forms.
pub mod coercion {
    use fair_lang_base::{Diagnosed, Leaf};

    use super::{Coercion, Wrap};
    use crate::kind::{NoVar, TyId};
    use fair_names::symbols::RecordId;

    /// As it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct Same;

    /// An int as the ratio it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct IntToRatio;

    /// A text written out, read as a path. No type says a text is written
    /// out, so only the stage that types a literal gives this.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct WrittenTextAsPath;

    /// `none` as an optional.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct Absent;

    /// A value of an enum whose variants carry nothing as the name of the
    /// variant it is.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct Variant;

    /// The value as it is, read at a type that holds it in another way,
    /// and then as the second says.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Wrapped<V = NoVar>(pub Wrap<V>, pub Box<Coercion<V>>);

    /// A value of a sum, by the arm it is of: each arm of the sum had, by
    /// its type, with how a value of it is read.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct ByArm<V = NoVar>(pub Box<[(TyId<V>, Coercion<V>)]>);

    /// A record as one it takes its fields from.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Upcast<V = NoVar> {
        /// The record it is read as.
        pub to: RecordId,
        /// How its type arguments are read as that record's.
        pub then: Box<Coercion<V>>,
    }

    /// Each element of a list or a set.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Element<V = NoVar>(pub Box<Coercion<V>>);

    /// Each key and each value of a map.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Pair<V = NoVar>(pub Box<Coercion<V>>, pub Box<Coercion<V>>);

    /// Each element of a tuple, in order.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Tuple<V = NoVar>(pub Box<[Coercion<V>]>);

    /// Each type argument of a record or an enum.
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub struct Args<V = NoVar>(pub Box<[Coercion<V>]>);

    /// The name of a record's declared value as that value.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub struct NameRead {
        /// The record the value is read as: its own, or one that takes from.
        pub to: RecordId,
    }
}

/// How a value of one type is read as a value of another.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum Coercion<V = NoVar> {
    /// As it is.
    Same(coercion::Same),
    /// An int as the ratio it is.
    IntToRatio(coercion::IntToRatio),
    /// A text written out, read as a path.
    WrittenTextAsPath(coercion::WrittenTextAsPath),
    /// As the wrap says, then as the coercion inside it.
    Wrap(coercion::Wrapped<V>),
    /// `none` as an optional.
    Absent(coercion::Absent),
    /// A value of a sum, by the arm it is of.
    Arms(coercion::ByArm<V>),
    /// A record as one it takes its fields from.
    Upcast(coercion::Upcast<V>),
    /// Each element of a list or a set.
    Element(coercion::Element<V>),
    /// Each key and each value of a map.
    Pair(coercion::Pair<V>),
    /// Each element of a tuple.
    Tuple(coercion::Tuple<V>),
    /// Each type argument of a record or an enum.
    Args(coercion::Args<V>),
    /// The name of a record's declared value as that value.
    Named(coercion::NameRead),
    /// A value of an enum as the name of its variant.
    Variant(coercion::Variant),
    /// A provider's value as the interface's.
    Provides(Provisions),
}

impl<V: TyVar> Coercion<V> {
    /// The words of how a value is read as another type: the one
    /// statement of a coercion's words.
    #[must_use]
    pub fn said(&self, types: &Types<V>, symbols: &Symbols) -> CitedText<Cited> {
        let ty = |ty: &TyId<V>| types.said(*ty, symbols);
        match self {
            Coercion::Same(_) => CitedText::from("as it is"),
            Coercion::IntToRatio(_) => CitedText::from("int to ratio"),
            Coercion::WrittenTextAsPath(_) => CitedText::from("written text as path"),
            Coercion::Absent(_) => CitedText::from("none as optional"),
            Coercion::Variant(_) => CitedText::from("value as the name of its variant"),
            Coercion::Provides(_) => CitedText::from("provider's value as the interface's"),
            Coercion::Wrap(coercion::Wrapped(wrap, then)) => {
                let wrap = match wrap {
                    Wrap::Lift => CitedText::from("lift to optional"),
                    Wrap::Present => CitedText::from("present"),
                    Wrap::Inject(arm) => CitedText::new().text("into arm ").then(&ty(arm)),
                    Wrap::Retype(Retype(RetypeKind::Widen)) => CitedText::from("widen"),
                    Wrap::Retype(Retype(RetypeKind::Forget(_))) => {
                        CitedText::from("forget refinement")
                    }
                    Wrap::Retype(Retype(RetypeKind::Asked(_))) => {
                        CitedText::from("asked refinement")
                    }
                };
                wrap.text(" (").then(&then.said(types, symbols)).text(")")
            }
            Coercion::Arms(coercion::ByArm(each)) => {
                let mut out = CitedText::from("by arm (");
                for (at, (arm, how)) in each.iter().enumerate() {
                    if at > 0 {
                        out = out.text(", ");
                    }
                    out = out
                        .then(&ty(arm))
                        .text(": ")
                        .then(&how.said(types, symbols));
                }
                out.text(")")
            }
            Coercion::Upcast(coercion::Upcast { then, .. }) => CitedText::new()
                .text("upcast (")
                .then(&then.said(types, symbols))
                .text(")"),
            Coercion::Element(coercion::Element(then)) => CitedText::new()
                .text("each element (")
                .then(&then.said(types, symbols))
                .text(")"),
            Coercion::Pair(coercion::Pair(key, value)) => CitedText::new()
                .text("pair (")
                .then(&key.said(types, symbols))
                .text(", ")
                .then(&value.said(types, symbols))
                .text(")"),
            Coercion::Tuple(coercion::Tuple(each)) => {
                let mut out = CitedText::from("tuple (");
                for (at, how) in each.iter().enumerate() {
                    if at > 0 {
                        out = out.text(", ");
                    }
                    out = out.then(&how.said(types, symbols));
                }
                out.text(")")
            }
            Coercion::Args(coercion::Args(each)) => {
                let mut out = CitedText::from("args (");
                for (at, how) in each.iter().enumerate() {
                    if at > 0 {
                        out = out.text(", ");
                    }
                    out = out.then(&how.said(types, symbols));
                }
                out.text(")")
            }
            Coercion::Named(coercion::NameRead { to }) => CitedText::new()
                .text("name as its value of ")
                .cite(symbols.path(to.symbol())),
        }
    }
}

impl<V> Coercion<V> {
    /// As it is.
    pub(crate) const SAME: Coercion<V> = Coercion::Same(coercion::Same);
    /// An int as the ratio it is.
    pub(crate) const INT_TO_RATIO: Coercion<V> = Coercion::IntToRatio(coercion::IntToRatio);
    /// `none` as an optional.
    pub(crate) const ABSENT: Coercion<V> = Coercion::Absent(coercion::Absent);
    /// A value of an enum as the name of its variant.
    pub(crate) const VARIANT: Coercion<V> = Coercion::Variant(coercion::Variant);

    /// `then` read at a type that holds it as `wrap` says.
    pub(crate) fn wrap(wrap: Wrap<V>, then: Coercion<V>) -> Coercion<V> {
        Coercion::Wrap(coercion::Wrapped(wrap, Box::new(then)))
    }

    /// A value of a sum, read by each arm as it says.
    pub(crate) fn arms(each: Box<[(TyId<V>, Coercion<V>)]>) -> Coercion<V> {
        Coercion::Arms(coercion::ByArm(each))
    }

    /// A record as the record `to` it takes from, its arguments read as `then`.
    pub(crate) fn upcast(to: RecordId, then: Coercion<V>) -> Coercion<V> {
        Coercion::Upcast(coercion::Upcast {
            to,
            then: Box::new(then),
        })
    }

    /// Each element read as `then` says.
    pub(crate) fn element(then: Box<Coercion<V>>) -> Coercion<V> {
        Coercion::Element(coercion::Element(then))
    }

    /// Each key read as `key` says and each value as `value`.
    pub(crate) fn pair(key: Coercion<V>, value: Coercion<V>) -> Coercion<V> {
        Coercion::Pair(coercion::Pair(Box::new(key), Box::new(value)))
    }

    /// Each element of a tuple read as `each` says, in order.
    pub(crate) fn tuple(each: Box<[Coercion<V>]>) -> Coercion<V> {
        Coercion::Tuple(coercion::Tuple(each))
    }

    /// Each type argument read as `each` says, in order.
    pub(crate) fn args(each: Box<[Coercion<V>]>) -> Coercion<V> {
        Coercion::Args(coercion::Args(each))
    }

    /// Whether the value stays as it is.
    #[must_use]
    pub const fn is_same(&self) -> bool {
        match self {
            Coercion::Same(_) => true,
            Coercion::IntToRatio(_)
            | Coercion::WrittenTextAsPath(_)
            | Coercion::Wrap(_)
            | Coercion::Absent(_)
            | Coercion::Arms(_)
            | Coercion::Upcast(_)
            | Coercion::Element(_)
            | Coercion::Pair(_)
            | Coercion::Tuple(_)
            | Coercion::Args(_)
            | Coercion::Named(_)
            | Coercion::Variant(_)
            | Coercion::Provides(_) => false,
        }
    }

    /// Whether the value is read at a type that holds it in the same way: as
    /// it is, or with a refinement asked of it or left behind.
    #[must_use]
    pub fn keeps_form(&self) -> bool {
        match self {
            Coercion::Same(_) => true,
            Coercion::Wrap(coercion::Wrapped(wrap, then)) => wrap.is_retype() && then.keeps_form(),
            Coercion::IntToRatio(_)
            | Coercion::WrittenTextAsPath(_)
            | Coercion::Absent(_)
            | Coercion::Arms(_)
            | Coercion::Upcast(_)
            | Coercion::Element(_)
            | Coercion::Pair(_)
            | Coercion::Tuple(_)
            | Coercion::Args(_)
            | Coercion::Named(_)
            | Coercion::Variant(_)
            | Coercion::Provides(_) => false,
        }
    }

    /// The provisions a provider's value is read through, none for any
    /// other reading.
    #[must_use]
    pub const fn provides(&self) -> Option<&Provisions> {
        match self {
            Coercion::Provides(by) => Some(by),
            Coercion::Same(_)
            | Coercion::IntToRatio(_)
            | Coercion::WrittenTextAsPath(_)
            | Coercion::Wrap(_)
            | Coercion::Absent(_)
            | Coercion::Arms(_)
            | Coercion::Upcast(_)
            | Coercion::Element(_)
            | Coercion::Pair(_)
            | Coercion::Tuple(_)
            | Coercion::Args(_)
            | Coercion::Named(_)
            | Coercion::Variant(_) => None,
        }
    }

    /// Set 105: whether reading a value so reads another value, where any
    /// part of it does. A wrap reads the same value, held another way.
    pub fn changes_value(&self) -> bool {
        match self {
            Coercion::Same(_)
            | Coercion::IntToRatio(_)
            | Coercion::WrittenTextAsPath(_)
            | Coercion::Absent(_) => false,
            Coercion::Wrap(coercion::Wrapped(_, then))
            | Coercion::Element(coercion::Element(then)) => then.changes_value(),
            Coercion::Pair(coercion::Pair(key, then)) => {
                key.changes_value() || then.changes_value()
            }
            Coercion::Args(coercion::Args(each)) | Coercion::Tuple(coercion::Tuple(each)) => {
                each.iter().any(Coercion::changes_value)
            }
            Coercion::Arms(coercion::ByArm(each)) => {
                each.iter().any(|(_, then)| then.changes_value())
            }
            Coercion::Upcast(_)
            | Coercion::Named(_)
            | Coercion::Variant(_)
            | Coercion::Provides(_) => true,
        }
    }

    /// Whether reading a value so asks a refinement of it, or of a part of it.
    #[must_use]
    pub fn owes(&self) -> bool {
        !self.asked().is_empty()
    }

    /// Each refinement that reading a value so asks of it, or of a part
    /// of it, once.
    #[must_use]
    pub fn asked(&self) -> Vec<RefineId> {
        let mut found = Vec::new();
        self.walk(&mut |how| {
            if let Coercion::Wrap(coercion::Wrapped(wrap, _)) = how {
                found.extend(wrap.asks());
            }
        });
        found.sort();
        found.dedup();
        found
    }

    /// The provisions that a value so read, or a part of it, is read through.
    #[must_use]
    pub fn provided(&self) -> Vec<&Provisions> {
        let mut found = Vec::new();
        self.walk(&mut |how| found.extend(how.provides()));
        found
    }

    /// Each record that a name is read as, where the value is one or a part
    /// of it is, once.
    #[must_use]
    pub fn names_read(&self) -> Vec<RecordId> {
        let mut found = Vec::new();
        self.walk(&mut |how| {
            if let Coercion::Named(named) = how {
                found.push(named.to);
            }
        });
        found.sort();
        found.dedup();
        found
    }

    /// Hands `each` how the value is read, and how each part of it is.
    fn walk<'a>(&'a self, each: &mut dyn FnMut(&'a Coercion<V>)) {
        each(self);
        match self {
            Coercion::Same(_)
            | Coercion::IntToRatio(_)
            | Coercion::WrittenTextAsPath(_)
            | Coercion::Absent(_)
            | Coercion::Named(_)
            | Coercion::Variant(_)
            | Coercion::Provides(_) => {}
            Coercion::Wrap(coercion::Wrapped(_, then))
            | Coercion::Upcast(coercion::Upcast { then, .. })
            | Coercion::Element(coercion::Element(then)) => then.walk(each),
            Coercion::Pair(coercion::Pair(key, value)) => {
                key.walk(each);
                value.walk(each);
            }
            Coercion::Arms(coercion::ByArm(arms)) => {
                arms.iter().for_each(|(_, how)| how.walk(each));
            }
            Coercion::Args(coercion::Args(parts)) | Coercion::Tuple(coercion::Tuple(parts)) => {
                parts.iter().for_each(|how| how.walk(each));
            }
        }
    }

    /// Whether it reads a text written out as a path, which is a path of
    /// its own and not the text.
    #[must_use]
    pub fn spells_path(&self) -> bool {
        match self {
            Coercion::WrittenTextAsPath(_) => true,
            Coercion::Wrap(coercion::Wrapped(wrap, then)) => wrap.is_retype() && then.spells_path(),
            Coercion::Same(_)
            | Coercion::IntToRatio(_)
            | Coercion::Absent(_)
            | Coercion::Arms(_)
            | Coercion::Upcast(_)
            | Coercion::Element(_)
            | Coercion::Pair(_)
            | Coercion::Tuple(_)
            | Coercion::Args(_)
            | Coercion::Named(_)
            | Coercion::Variant(_)
            | Coercion::Provides(_) => false,
        }
    }
}

// Written by hand: a derive would bound each form by the coercion it
// holds, which asks the solver the impl it is answering.
impl<P, V> Parts<P> for Coercion<V>
where
    TyId<V>: Parts<P>,
    Wrap<V>: Parts<P>,
{
    fn parts(&self, each: &mut dyn FnMut(P)) {
        match self {
            Coercion::Same(_)
            | Coercion::IntToRatio(_)
            | Coercion::WrittenTextAsPath(_)
            | Coercion::Absent(_)
            | Coercion::Named(_)
            | Coercion::Variant(_)
            | Coercion::Provides(_) => {}
            Coercion::Wrap(coercion::Wrapped(wrap, then)) => {
                wrap.parts(each);
                then.parts(each);
            }
            Coercion::Arms(coercion::ByArm(arms)) => {
                for (arm, then) in arms {
                    arm.parts(each);
                    then.parts(each);
                }
            }
            Coercion::Upcast(coercion::Upcast { then, .. })
            | Coercion::Element(coercion::Element(then)) => then.parts(each),
            Coercion::Pair(coercion::Pair(key, value)) => {
                key.parts(each);
                value.parts(each);
            }
            Coercion::Args(coercion::Args(args)) | Coercion::Tuple(coercion::Tuple(args)) => {
                args.iter().for_each(|how| how.parts(each));
            }
        }
    }
}

impl<V, W, M: ?Sized, E> MapParts<W, M, E> for Coercion<V>
where
    TyId<V>: MapParts<W, M, E, Out = TyId<W>>,
    Wrap<V>: MapParts<W, M, E, Out = Wrap<W>>,
{
    type Out = Coercion<W>;

    fn try_map_parts(&self, by: &mut M) -> Result<Coercion<W>, E> {
        Ok(match self {
            Coercion::Same(form) => Coercion::Same(*form),
            Coercion::IntToRatio(form) => Coercion::IntToRatio(*form),
            Coercion::WrittenTextAsPath(form) => Coercion::WrittenTextAsPath(*form),
            Coercion::Absent(form) => Coercion::Absent(*form),
            Coercion::Named(form) => Coercion::Named(*form),
            Coercion::Variant(form) => Coercion::Variant(*form),
            Coercion::Provides(provisions) => Coercion::Provides(provisions.clone()),
            Coercion::Wrap(coercion::Wrapped(wrap, how)) => {
                let wrap = wrap.try_map_parts(by)?;
                Coercion::Wrap(coercion::Wrapped(wrap, how.try_map_parts(by)?))
            }
            Coercion::Arms(coercion::ByArm(arms)) => {
                let arms = arms
                    .iter()
                    .map(|(arm, how)| Ok((arm.try_map_parts(by)?, how.try_map_parts(by)?)))
                    .collect::<Result<_, E>>()?;
                Coercion::Arms(coercion::ByArm(arms))
            }
            Coercion::Upcast(coercion::Upcast { to, then: how }) => {
                Coercion::Upcast(coercion::Upcast {
                    to: *to,
                    then: how.try_map_parts(by)?,
                })
            }
            Coercion::Element(coercion::Element(how)) => {
                Coercion::Element(coercion::Element(how.try_map_parts(by)?))
            }
            Coercion::Pair(coercion::Pair(key, value)) => {
                let key = key.try_map_parts(by)?;
                Coercion::Pair(coercion::Pair(key, value.try_map_parts(by)?))
            }
            Coercion::Tuple(coercion::Tuple(elems)) => {
                let elems = elems
                    .iter()
                    .map(|how| how.try_map_parts(by))
                    .collect::<Result<_, E>>()?;
                Coercion::Tuple(coercion::Tuple(elems))
            }
            Coercion::Args(coercion::Args(args)) => {
                let args = args
                    .iter()
                    .map(|how| how.try_map_parts(by))
                    .collect::<Result<_, E>>()?;
                Coercion::Args(coercion::Args(args))
            }
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
enum RetypeKind {
    Widen,
    Forget(RefineId),
    Asked(RefineId),
}

/// How a value is read at a type with the same values as its own, up to
/// a refinement.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct Retype(RetypeKind);

impl Retype {
    /// At a type that holds more of the same values.
    const WIDEN: Retype = Retype(RetypeKind::Widen);

    /// At the type a refined type refines, leaving the refinement behind.
    const fn forget(refine: RefineId) -> Retype {
        Retype(RetypeKind::Forget(refine))
    }

    /// At a refined type, which asks the refinement of the value.
    const fn asked(refine: RefineId) -> Retype {
        Retype(RetypeKind::Asked(refine))
    }

    /// The refinement it asks of the value, none where it asks none.
    #[must_use]
    const fn asks(self) -> Option<RefineId> {
        match self.0 {
            RetypeKind::Asked(refine) => Some(refine),
            RetypeKind::Widen | RetypeKind::Forget(_) => None,
        }
    }
}

/// How a value is read, as it is, at a type that holds it in another way.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum Wrap<V = NoVar> {
    /// As the optional that holds it.
    Lift,
    /// As the value of an optional that is not `none`.
    Present,
    /// As the arm of a sum: the arm by its type, the same name a part's
    /// step into the arm gives it.
    Inject(TyId<V>),
    /// At a type with the same values, so with the same representation.
    Retype(Retype),
}

impl<V> Wrap<V> {
    /// The refinement it asks of the value, none where it asks none.
    const fn asks(&self) -> Option<RefineId> {
        match self {
            Wrap::Retype(retype) => retype.asks(),
            Wrap::Lift | Wrap::Present | Wrap::Inject(_) => None,
        }
    }

    /// Whether it reads the value at a type with the same values.
    const fn is_retype(&self) -> bool {
        match self {
            Wrap::Retype(_) => true,
            Wrap::Lift | Wrap::Present | Wrap::Inject(_) => false,
        }
    }
}
