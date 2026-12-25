//! How the solver holds the values of one sort the interpreter folds a type to: one
//! case per form, with each question an operation asks of a sort's form
//! answered by one method here, by one match.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use fair_interp::interp::handles::{ArmAt, Enumerated, OpaqueSort, PartAt, Token};
use fair_lang_base::Rational;
use fair_solve::{
    AnySort, BoolS, Collection, DataValue, Engine, FinS, FinSort, MapSort, Number, SeqSort,
    SetSort, Sort as SolverSort, Sorted, Sx, Term,
};
use fair_value::EvalValue;

use super::{
    DataFamily, DataLayouts, Fault, Lowered, ModelRead, Native, NoTerm, Reflected, SolverKey,
    Solving, Sort, Source, Truth, Value,
};

/// The values of one sort, as the solver holds them.
#[derive(Debug)]
pub(crate) enum Encoding<'m, 's> {
    /// Truths.
    Truth,
    /// Whole numbers.
    Int,
    /// Exact ratios.
    Ratio,
    /// Texts, sequences of chars.
    Text,
    /// Lists of the sort `of`.
    List { of: Sort<'m, 's>, sort: SeqSort<'s> },
    /// Sets of the sort `of`.
    Set { of: Sort<'m, 's>, sort: SetSort<'s> },
    /// Maps from `key` to `held`.
    Map {
        key: Sort<'m, 's>,
        held: Sort<'m, 's>,
        sort: MapSort<'s>,
    },
    /// A fieldless enum's values, one value of the finite sort each.
    Finite {
        sort: FinSort<'s>,
        of: Enumerated<'m>,
    },
    /// Values known only by identity.
    Opaque {
        sort: AnySort<'s>,
        of: OpaqueSort<'m>,
    },
    /// Values of a data family at some arguments, of a sort made with it.
    Data {
        sort: AnySort<'s>,
        family: Rc<DataFamily<'m, 's>>,
    },
    /// The sort of a type with no meaning, for this reason: every value of
    /// it is none.
    Unmeant(NoTerm<'m>),
}

impl<'m, 's> Encoding<'m, 's> {
    /// The solver's sort of its values.
    ///
    /// # Errors
    /// It has no meaning, or a sort it is made of has none.
    pub(crate) fn solver(
        &self,
        engine: &mut Engine<'s, SolverKey>,
    ) -> Result<SolverSort<'s>, NoTerm<'m>> {
        todo!()
    }

    /// `a = b`, two values of it.
    pub(crate) fn equal(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// `a < b`, two values of it: numbers by their order, truths false
    /// first, any other by the order evaluation gives values.
    pub(crate) fn less(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// `a ≤ b`, as [`Encoding::less`] orders them.
    pub(crate) fn at_most(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// That `a` comes before `b`, as evaluation orders values: a function
    /// of the solver the checker computes at the values a model gives.
    fn before(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// How many members `of`, a value of it, holds, of the whole-number
    /// sort `int`: a collection's count, a text's length. Of a data value,
    /// the length of its part at the arm it is of, a fault where that part
    /// has no length.
    pub(crate) fn length(
        &self,
        w: &mut Solving<'m, '_, 's>,
        of: &Lowered<'m, 's>,
        int: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The number `n` as a value of it: a whole number of the int sort, a
    /// ratio of the ratio sort.
    pub(crate) fn whole_number(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        n: Rational,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The value of it that `token` is: one constant per token, distinct
    /// from every other the domain wrote of the sort.
    pub(crate) fn opaque_token(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        token: Token<'m>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The value of it `arm` makes of `parts`.
    pub(crate) fn make(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        arm: ArmAt<'m>,
        parts: &[Lowered<'m, 's>],
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The part `part` of `v`, a value of it.
    pub(crate) fn part(
        &self,
        w: &mut Solving<'m, '_, 's>,
        v: &Lowered<'m, 's>,
        part: PartAt<'m>,
        part_sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// The sort of the members of a value of it, a list or a set.
    ///
    /// # Errors
    /// It has no meaning, or holds no members.
    pub(crate) fn element(&self) -> Result<Sort<'m, 's>, NoTerm<'m>> {
        todo!()
    }

    /// The sort of the values held by a map.
    ///
    /// # Errors
    /// It has no meaning, or is no map.
    pub(crate) fn held(&self) -> Result<Sort<'m, 's>, NoTerm<'m>> {
        todo!()
    }

    /// The value of it, an optional, that holds `held`, or holds none. The
    /// present arm is the one of one part, the absent arm the one of none.
    pub(crate) fn optional(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        held: Option<Lowered<'m, 's>>,
    ) -> Value<'m, 's> {
        todo!()
    }

    /// That `v`, a value of it, is of `arm`.
    pub(crate) fn is_arm(
        &self,
        w: &mut Solving<'m, '_, 's>,
        v: &Lowered<'m, 's>,
        arm: ArmAt<'m>,
    ) -> Truth<'m, 's> {
        todo!()
    }

    /// The value a model's `value` of it is, as evaluation's; none where
    /// it reads as no value of it. An opaque value reads by the model
    /// `read` it is of, and as none where there is no model, as a search
    /// computing a native gives one.
    ///
    /// # Errors
    /// The model's value is not of this sort: the solver's or the checker's
    /// fault.
    pub(crate) fn read_back(
        &self,
        value: &fair_solve::Value,
        layouts: &DataLayouts<'m, 's>,
        read: Option<&ModelRead<'_, 'm, '_, 's>>,
    ) -> Result<Option<EvalValue>, NoTerm<'m>> {
        todo!()
    }

    /// Each of `ones`, of the sort `of`, read back, none where one has no
    /// value.
    fn each_back<'v>(
        of: &Sort<'m, 's>,
        ones: impl IntoIterator<Item = &'v fair_solve::Value>,
        layouts: &DataLayouts<'m, 's>,
        read: Option<&ModelRead<'_, 'm, '_, 's>>,
    ) -> Result<Option<Vec<EvalValue>>, NoTerm<'m>> {
        todo!()
    }

    /// The model's value evaluation's `value` of it is, for a function the
    /// checker computes; none where it has no such value, as an opaque
    /// value none of the model's is.
    ///
    /// # Errors
    /// The value is not of this sort: the checker's fault.
    pub(crate) fn model_value(
        &self,
        model: &'m fair_sema::model::Modelled,
        layouts: &DataLayouts<'m, 's>,
        value: &EvalValue,
    ) -> Result<Option<fair_solve::Value>, NoTerm<'m>> {
        todo!()
    }

    /// Each of `items`, of the sort `of`, as the model's value, none where
    /// one has no value.
    fn each_model<'v>(
        &self,
        model: &'m fair_sema::model::Modelled,
        layouts: &DataLayouts<'m, 's>,
        items: impl IntoIterator<Item = &'v EvalValue>,
    ) -> Result<Option<Vec<fair_solve::Value>>, NoTerm<'m>> {
        todo!()
    }
}
