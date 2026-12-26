//! `interpret`'s one match over a term's forms: each form's meaning stated
//! once over a domain. Where every operand of an operation is a value the
//! interpreter knows, it computes the result with the value's own method; where one
//! is not, it writes the known operands through the domain's leaf
//! constructors and asks the domain's operation.

use std::convert::Infallible;

use fair_base::OutOfRange;
use fair_lang_base::{NumError, Rational};
use fair_names::symbols::{ConstId, FieldId, Group as _, RecordId, Sym, ValueId, VariantId};
use fair_syntax::{LiteralPart, NodeRef};
use fair_terms::{
    Arith, Atom as TermAtom, Binder, Binding, CallRef, Cond, Constructed, Domain, Fact,
    FieldSource, Form, HoleLimit, LocalRef, Logic, Op, Operation, Ordered, Owed,
    Place as PlacePath, PlaceRoot, SetMade, TermRef, Undecided, Viewed, Written,
};
use fair_types::kind::TyId;
use fair_value::{Bound as Limit, Common, Interim, NoValue, Value};

use crate::eval::FRAMES;
use crate::moment::Moment;
use fair_sema::form::Valued;
use fair_sema::model::place::{Place, Root};
use fair_sema::term::Contract;

use super::atom::{Atom, AtomOf};
use super::calls::by_theory;
use super::fold::{Case, Fold, all_known};
use super::handles::PartOf;
use super::handles::{Given, GivenOf, Why};
use super::interpreted::{Kept, KnownAs, Once};
use super::laws::Head;
use super::machine::opened_body;
use super::session::{
    BoundLocals, CallReading, LocalBound, Meaning, Meant, Opens, ReadAt, Repr, Session, Truthful,
};
use super::sorts::{FamilyOf, Shape};
use super::theory::{Theory, World};
use super::truths;

/// Two numbers as values of one number type, and that type's sort.
type CommonNumbers<V, S> = (V, V, S);

/// The known value `value`, of `ty`.
pub(super) fn known_of<'m, W: Theory<'m>>(value: Value, ty: TyId) -> Meant<'m, W> {
    todo!()
}

/// Each int from `low` to `high`.
fn ints(low: Rational, high: Rational, at: NodeRef) -> Result<Vec<Value>, NoValue> {
    todo!()
}

/// Domain and condition bounds stated on an undecided body.
#[derive(Clone, Copy)]
pub(super) struct UndecidedBounds<'m> {
    pub domain: Option<Domain<Viewed<'m>>>,
    pub holds: Option<Cond<Viewed<'m>>>,
}

/// Domain and condition bounds stated on `root` when it is `Form::Undecided`.
pub(super) fn undecided_limits(root: TermRef<'_>) -> Option<UndecidedBounds<'_>> {
    todo!()
}

/// Leading universal type quantifiers and implication guards peeled from a
/// pure rule so the solver proves and reads back ground goal-level atoms
/// instead of lowering the entire rule body inside a binder.
#[derive(Clone, Debug)]
pub struct SkolemPlan<'m> {
    /// Universally quantified variables `(local, type, span)` peeled from the prefix.
    pub(super) vars: Vec<(LocalRef<'m>, TyId, NodeRef)>,
    /// Implication premises and `where` filters peeled from the prefix.
    pub(super) guards: Vec<TermRef<'m>>,
    /// Remaining goal body under `vars` and `guards`.
    pub(super) body: TermRef<'m>,
}

impl SkolemPlan<'_> {
    /// Whether it peels a variable.
    #[must_use]
    pub fn binds(&self) -> bool {
        todo!()
    }
}

/// Peels leading `∀ vars ∈ Domain::Type(ty) [where filter]` and `P ⇒ ...`
/// prefixes from `rule`, returning `None` when the rule has no leading
/// type-domain universal quantifier.
pub(super) fn skolem_plan(rule: Contract<'_>) -> Option<SkolemPlan<'_>> {
    todo!()
}

/// The plan of `rule` with at most the first `most` variables its leading
/// `∀` binds peeled: a `∀` that binds one past them stays in the body.
fn peeled<'m>(rule: Contract<'m>, most: usize) -> Option<SkolemPlan<'m>> {
    todo!()
}

/// The plan of a rule read as a law or asked whether it can hold: its
/// leading `∀` and guards peeled, or, where it has no leading `∀`, its
/// condition as the one guard.
pub(super) fn law_plan(rule: Contract<'_>) -> SkolemPlan<'_> {
    todo!()
}

/// [`law_plan`] with at most the first `most` variables peeled.
pub(super) fn law_plan_of(rule: Contract<'_>, most: usize) -> SkolemPlan<'_> {
    todo!()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Lowers a skolemized pure rule at goal level: creates a goal-level atom
    /// for each peeled variable, assumes each peeled guard, and returns the
    /// truth of the remaining body.
    pub(super) fn skolem_rule_truth(
        &mut self,
        plan: &SkolemPlan<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Lowers a skolemized rule that rests on an op with no body: each
    /// peeled variable an atom, held to its value in `inputs` where they are
    /// some; each peeled guard that reads such an op a premise of the body,
    /// since an op that never meets it leaves the rule true; each other
    /// guard given.
    pub(super) fn stated_rule_truth(
        &mut self,
        plan: &SkolemPlan<'m>,
        inputs: Option<&[fair_value::EvalValue]>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// What the term `t` means in the frame on top: the one entry for a
    /// term, which reads it in a frame that reads its calls where it reads
    /// them, with its type read in the frames on top.
    pub(super) fn meant(&mut self, t: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// What `t` means, where a record built keeps each field that has a
    /// value as it is and each other field as the reason it has none, so
    /// the record is a known partial value.
    pub(super) fn partial_of(&mut self, t: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// The truth of the term `t`.
    pub(super) fn truth_term(&mut self, t: TermRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That the rule `rule` holds in the frame on top: its condition,
    /// where it has one, implies what it states.
    pub(super) fn implied(&mut self, rule: Contract<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That `then` holds where `when` does, each a term of one rule.
    pub(super) fn implies(
        &mut self,
        when: Option<TermRef<'m>>,
        then: TermRef<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// The refinement goal: in a goal frame read before the step and,
    /// primed, after it, each fact of `owed` given, and the truth that
    /// the refinement it asks holds of its value's asked part. The frame
    /// stays the goal's, which a readback reads.
    pub(super) fn met(&mut self, owed: Owed<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// The refinement goal's parts, in the frame on top: each fact of
    /// `owed` given, then each part of its value's asked part with the
    /// truth that the refinement holds of it. `met` is all of them; an
    /// evaluation reads them one by one.
    ///
    /// # Errors
    /// The value, or a part on its path, has no meaning.
    pub(super) fn met_parts(
        &mut self,
        owed: Owed<'m>,
        w: &mut W,
    ) -> Result<super::parts::AskedParts<'m, W>, Why> {
        todo!()
    }

    /// Binds the unbound goal local on one side of an equality `cond`
    /// states, or of each of its conjuncts, to the known value of the
    /// other side.
    fn fix(&mut self, cond: TermRef<'m>, w: &mut W) {
        todo!()
    }

    /// What the fact `fact` says, or none where it says nothing a model
    /// could break.
    pub(super) fn fact(&mut self, fact: &Fact<Viewed<'m>>, w: &mut W) -> Option<Truthful<'m, W>> {
        todo!()
    }

    /// The meaning of each form of a term: the one match. A term read at a case
    /// takes one of its steps, and has no value where none is left.
    fn form_mode(&mut self, t: TermRef<'m>, partial: bool, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// One of the core operations of [`Form::Op`].
    fn operation(
        &mut self,
        t: TermRef<'m>,
        op: Operation<Viewed<'m>>,
        partial: bool,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `¬ of`: the truth opposite to that of `of`.
    fn negated_truth(&mut self, t: TermRef<'m>, of: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// `- of`: the number opposite to that of `of`.
    fn negated_number(&mut self, t: TermRef<'m>, of: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// The term `t`, whose value is written in it.
    fn written(&self, t: TermRef<'m>) -> Meaning<'m, W> {
        todo!()
    }

    /// Why the term `t` writes no value: a number whose unit has no scale or
    /// an error, or that overflows, has that reason.
    fn unwritten(&self, t: TermRef<'m>) -> Why {
        todo!()
    }

    /// The domain's value of `meant`, read as a value of `to`: a known
    /// value written at it, and an int where a ratio is asked as the ratio.
    pub(super) fn fit_value(
        &mut self,
        meant: Meant<'m, W>,
        to: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// Two numbers as values of one number type, with its sort: the wider
    /// of the two types.
    pub(super) fn common_numbers(
        &mut self,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        w: &mut W,
    ) -> Result<CommonNumbers<W::Value, W::Sort>, Why> {
        todo!()
    }

    /// The law trigger of `head`, with its operands, that the term met:
    /// noted only where some law wants its form, and where the
    /// interpretation gives laws.
    fn trigger(
        &mut self,
        head: Option<Head>,
        operands: &[&Meant<'m, W>],
        w: &mut W,
    ) -> Option<usize> {
        todo!()
    }

    /// The value of the const `of`, of `ty`, read at `at`: what the goal
    /// read of it before, else what the interpretation computes of it, else
    /// its body as it says, kept for the goal.
    pub(super) fn constant_value(
        &mut self,
        of: ConstId,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// What the const `of` is known whole as, where its body is no value
    /// left undecided.
    pub(super) fn const_known(&mut self, of: ConstId, w: &mut W) -> Option<KnownAs> {
        todo!()
    }

    /// The const `of` as its body says: where the body is a value left
    /// undecided, one value of its type for every goal that reads it,
    /// with what bounds it given, so a choice the design leaves open is
    /// every value at once; and otherwise its body, read over those.
    fn const_chosen(&mut self, of: ConstId, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// What the declared value `of` means, of `ty`, read at `at`: what the
    /// interpretation computes of it, else its body's meaning in a frame of
    /// its own, asked once per goal and kept in `memo.declared`. A term that
    /// names it and a name read as its value both read it.
    pub(super) fn declared_value(
        &mut self,
        of: ValueId,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The meaning of the body of the declared value `of`, in a frame of
    /// its own.
    pub(super) fn declared_body(&mut self, of: ValueId, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// A value the design leaves undecided at `t`, of the goal's body: an
    /// atom with what bounds it given.
    fn undecided(
        &mut self,
        t: TermRef<'m>,
        of: Option<Domain<Viewed<'m>>>,
        holds: Option<Cond<Viewed<'m>>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// A template filled: the text a known template and a known hole
    /// record make, or what the domain fills of the template and its holes.
    fn fill(
        &mut self,
        t: TermRef<'m>,
        template: TermRef<'m>,
        holes: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// Each field of a record or a variant built in `t`, from what gives
    /// it, each as a value of the type its line gives the field.
    fn inits(
        &mut self,
        t: TermRef<'m>,
        spread_terms: &[TermRef<'m>],
        fields: &[(FieldId, FieldSource<Viewed<'m>>)],
        w: &mut W,
    ) -> Result<Vec<(FieldId, Meant<'m, W>)>, Why> {
        todo!()
    }

    /// A record built in `t`, keeping each field that has a known value as
    /// it is and each other field as the reason it has none, falling back
    /// to [`Self::meant`] when a field holds a domain value.
    fn partial_record(
        &mut self,
        t: TermRef<'m>,
        of: RecordId,
        spread_terms: &[TermRef<'m>],
        fields: &[(FieldId, FieldSource<Viewed<'m>>)],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// A field each arm has, read at the arm the value is of: the value
    /// read is the one there.
    fn arm_field(
        &mut self,
        t: TermRef<'m>,
        of: TermRef<'m>,
        fields: &[FieldId],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The domain's value of a field each arm of `ty` has, of `value`, of
    /// the type `result`: the field of the arm it is at.
    fn arm_field_asked(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        result: TyId,
        fields: &[FieldId],
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// What a place holds after the step. Read of no step, or of a value
    /// that is no place, it is any value of its type.
    fn primed(
        &mut self,
        t: TermRef<'m>,
        path: &PlacePath<Viewed<'m>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value at `path` of the record `atom` stands for, of the type
    /// `ty`, read field by field, so each record on the way that the step
    /// keeps is the atom it was, with what its type asks.
    fn through(
        &mut self,
        atom: Atom,
        ty: TyId,
        path: &[FieldId],
        t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// Whether the step keeps the place `atom` stands for to its moment,
    /// or the goal is asked across no step.
    fn kept_through(&self, atom: &Atom) -> bool {
        todo!()
    }

    /// `[a, b]`: the list the interpreter knows where each item is known, and else
    /// the domain's list of the items with its elements remembered.
    fn listed(&mut self, t: TermRef<'m>, items: &[TermRef<'m>], w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// `{a, b}`: the set the interpreter knows where each item is known, and else
    /// the domain's set of the items.
    fn set_of_items(&mut self, t: TermRef<'m>, items: &[TermRef<'m>], w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// `{ k: v, ... }`: the map the interpreter knows where each key and value is known,
    /// and else the domain's map of the entries.
    fn map_of_entries(
        &mut self,
        t: TermRef<'m>,
        entries: &[(TermRef<'m>, TermRef<'m>)],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The list or set `t` of `items`: the value `known` makes of the
    /// items' known values where each is known, and else what `ask` has
    /// the domain make of the items read as its element type.
    fn items_made(
        &mut self,
        t: TermRef<'m>,
        items: &[TermRef<'m>],
        known: impl FnOnce(Vec<Value>) -> Value,
        ask: impl FnOnce(&mut W, &W::Sort, Vec<W::Value>) -> W::Value,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `a .. b` as a set: the numbers from one to the other.
    fn ranged(
        &mut self,
        t: TermRef<'m>,
        low: TermRef<'m>,
        high: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// An operator of logic: the right operand is read only where the
    /// left does not settle the result.
    fn logic(
        &mut self,
        t: TermRef<'m>,
        op: Logic,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The disjunction `joined` of `left`, read as `read`, and `right`, as the
    /// step that makes its calls reads it: the calls of the disjunct that holds
    /// are made, so where the left one holds, no call that only the right one
    /// names is.
    fn one_chosen(
        &mut self,
        joined: Meant<'m, W>,
        (left, read): (TermRef<'m>, Meant<'m, W>),
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That the two calls' arguments are each equal, read here.
    fn same_args(&mut self, one: CallRef<'m>, other: CallRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// `=`: the two sides equal, on the fields compared where `common`
    /// names some.
    fn compared(
        &mut self,
        t: TermRef<'m>,
        common: &Common,
        left_t: TermRef<'m>,
        right_t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// An order between two numbers: an optional that holds `none` is in
    /// no order.
    pub(super) fn ordered(
        &mut self,
        t: TermRef<'m>,
        op: Ordered,
        left_t: TermRef<'m>,
        right_t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That the count `left`, or `right` where `op` is `≥`, stays at most
    /// one past its most, the other side: what a step a guard `≤` or `≥`
    /// allows that adds one reaches.
    pub(super) fn ordered_past(
        &mut self,
        op: Ordered,
        left_t: TermRef<'m>,
        right_t: TermRef<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// `left op right` for an operator of arithmetic, in the term `t`.
    fn arithmetic(
        &mut self,
        t: TermRef<'m>,
        op: Arith,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `a ∪ b`, `a ∩ b` or `a ∖ b`: a list counts as its members.
    fn set_made(
        &mut self,
        t: TermRef<'m>,
        op: SetMade,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `a ⊆ b`: each member of the left is a member of the right.
    fn subset_of(
        &mut self,
        t: TermRef<'m>,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The domain's value of `meant` read as a set of the type `set_ty`:
    /// a list is the set of its members.
    fn set_value(&mut self, meant: Meant<'m, W>, set_ty: TyId, w: &mut W) -> Result<W::Value, Why> {
        todo!()
    }

    /// `a ++ b`: the elements of `a`, then those of `b`.
    fn concatenated(
        &mut self,
        t: TermRef<'m>,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }
}
