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
        Ok(match self {
            Encoding::Truth => SolverSort::BOOL,
            Encoding::Int => SolverSort::INT,
            Encoding::Ratio => SolverSort::RAT,
            Encoding::Text => engine.text_sort().sort(),
            Encoding::List { sort, .. } => sort.sort(),
            Encoding::Set { sort, .. } => sort.sort(),
            Encoding::Map { sort, .. } => sort.sort(),
            Encoding::Finite { sort, .. } => SolverSort::from(*sort),
            Encoding::Opaque { sort, .. } | Encoding::Data { sort, .. } => SolverSort::from(*sort),
            Encoding::Unmeant(why) => return Err(why.clone()),
        })
    }

    /// `a = b`, two values of it.
    pub(crate) fn equal(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        match self {
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. }
            | Encoding::Data { .. } => w.engine.same(a.term(), b.term()).map_err(NoTerm::from),
        }
    }

    /// `a < b`, two values of it: numbers by their order, truths false
    /// first, any other by the order evaluation gives values.
    pub(crate) fn less(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        match self {
            Encoding::Int | Encoding::Ratio => {
                let (a, b): (Number<'s>, Number<'s>) = (a.narrow()?, b.narrow()?);
                Ok(w.engine.lt(a, b)?)
            }
            Encoding::Truth => {
                let (a, b): (Sx<'s, BoolS>, Sx<'s, BoolS>) = (a.narrow()?, b.narrow()?);
                let not_a = w.engine.not(a);
                Ok(w.engine.and(&[not_a, b]))
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. }
            | Encoding::Data { .. } => self.before(w, a, b),
        }
    }

    /// `a ≤ b`, as [`Encoding::less`] orders them.
    pub(crate) fn at_most(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        match self {
            Encoding::Int | Encoding::Ratio => {
                let (a, b): (Number<'s>, Number<'s>) = (a.narrow()?, b.narrow()?);
                Ok(w.engine.le(a, b)?)
            }
            Encoding::Truth => {
                let (a, b): (Sx<'s, BoolS>, Sx<'s, BoolS>) = (a.narrow()?, b.narrow()?);
                let not_a = w.engine.not(a);
                Ok(w.engine.or(&[not_a, b]))
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. }
            | Encoding::Data { .. } => {
                let ahead = self.before(w, a, b)?;
                let same = self.equal(w, a, b)?;
                Ok(w.engine.or(&[ahead, same]))
            }
        }
    }

    /// That `a` comes before `b`, as evaluation orders values: a function
    /// of the solver the checker computes at the values a model gives.
    fn before(
        &self,
        w: &mut Solving<'m, '_, 's>,
        a: &Lowered<'m, 's>,
        b: &Lowered<'m, 's>,
    ) -> Truth<'m, 's> {
        let sort = self.solver(w.engine)?;
        let family = *w.families.before.get_or_init(|| w.engine.family());
        let before = w.engine.function(family, &[sort, sort], SolverSort::BOOL);
        w.engine.computed(before);
        w.natives
            .entry(before)
            .or_insert_with(|| Native::Before(Rc::clone(a.sort())));
        let ahead = w.engine.apply(before, &[a.term(), b.term()])?;
        Ok(ahead.narrow()?)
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
        match self {
            Encoding::Text | Encoding::List { .. } | Encoding::Set { .. } => {
                let of: Collection<'s> = of.narrow()?;
                Ok(Lowered::of(w.engine.count(of), int))
            }
            Encoding::Data { sort, .. } => {
                let known = w.engine.made_fields(of.term()).and_then(|(place, fields)| {
                    let [inner] = fields.as_slice() else {
                        return None;
                    };
                    let shape = w.layouts.get(sort)?;
                    let (_, [(_, held)]) = shape.arms().nth(place)? else {
                        return None;
                    };
                    matches!(held.as_ref(), Encoding::Set { .. }).then(|| (*inner, Rc::clone(held)))
                });
                if let Some((inner, held)) = known {
                    return held.length(w, &Lowered::of(inner, &held), int);
                }
                let shape = w.layouts.get(sort).ok_or(Fault::Misformed)?;
                let mut arms = Vec::new();
                for (arm, parts) in shape.arms() {
                    let [(part, held)] = parts else {
                        return Err(Fault::Misformed.into());
                    };
                    arms.push((arm, *part, Rc::clone(held)));
                }
                let mut cases = Vec::with_capacity(arms.len());
                for (arm, part, held) in arms {
                    let at = self.part(w, of, part, &held)?;
                    let length = held.length(w, &at, int)?;
                    cases.push((self.is_arm(w, of, arm)?, length.term()));
                }
                let Some(((_, last), rest)) = cases.split_last() else {
                    return Err(Fault::Misformed.into());
                };
                let mut chosen = *last;
                for (when, length) in rest.iter().rev() {
                    chosen = w.engine.ite(*when, *length, chosen)?;
                }
                Ok(Lowered::of(chosen, int))
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. } => Err(Fault::Misformed.into()),
        }
    }

    /// The number `n` as a value of it: a whole number of the int sort, a
    /// ratio of the ratio sort.
    pub(crate) fn whole_number(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        n: Rational,
    ) -> Value<'m, 's> {
        let term: Term<'s> = match &**self {
            Encoding::Int => {
                let whole = n.as_int().ok_or(Fault::Misformed)?;
                w.engine.int(whole).into()
            }
            Encoding::Ratio => w.engine.rat(n).into(),
            Encoding::Unmeant(why) => return Err(why.clone()),
            Encoding::Truth
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. }
            | Encoding::Data { .. } => return Err(Fault::Misformed.into()),
        };
        Ok(Lowered::of(term, self))
    }

    /// The value of it that `token` is: one constant per token, distinct
    /// from every other the domain wrote of the sort.
    pub(crate) fn opaque_token(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        token: Token<'m>,
    ) -> Value<'m, 's> {
        let sort = match &**self {
            Encoding::Opaque { sort, .. } => *sort,
            Encoding::Unmeant(why) => return Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Data { .. } => return Err(Fault::Misformed.into()),
        };
        let held = token.read_back();
        let same = |one: &Reflected<'m, 's>| one.sort == sort;
        if let Some(found) = w
            .reflected
            .iter()
            .find(|one| same(one) && one.token.read_back() == held)
        {
            return Ok(Lowered::of(found.term, self));
        }
        let key = w.own_key();
        let term = w.engine.var(sort, key);
        let others: Vec<Term<'s>> = (w.reflected.iter())
            .filter(|one| same(one))
            .map(|one| Term::from(one.term))
            .collect();
        for other in others {
            let differs = (w.engine.same(term, other))
                .map(|same| w.engine.not(same))
                .map_err(NoTerm::from);
            w.goal.give(Source::Distinct, differs);
        }
        w.reflected.push(Reflected { sort, token, term });
        Ok(Lowered::of(term, self))
    }

    /// The value of it `arm` makes of `parts`.
    pub(crate) fn make(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        arm: ArmAt<'m>,
        parts: &[Lowered<'m, 's>],
    ) -> Value<'m, 's> {
        match &**self {
            Encoding::Finite { sort, .. } => {
                let at = sort.value(arm.index()).ok_or(Fault::Misformed)?;
                Ok(Lowered::of(w.engine.fin(at), self))
            }
            Encoding::Data { sort, .. } => {
                let parts: Vec<Term<'s>> = parts.iter().map(Lowered::term).collect();
                let at = usize::try_from(arm.index()).map_err(|_| Fault::Misformed)?;
                Ok(Lowered::of(w.engine.make(*sort, at, &parts)?, self))
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Opaque { .. } => Err(Fault::Misformed.into()),
        }
    }

    /// The part `part` of `v`, a value of it.
    pub(crate) fn part(
        &self,
        w: &mut Solving<'m, '_, 's>,
        v: &Lowered<'m, 's>,
        part: PartAt<'m>,
        part_sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        match self {
            Encoding::Data { sort: own, family } => {
                let (arm, place) = (part.arm().index(), part.index());
                let result = part_sort.solver(w.engine)?;
                if let Some((variant, fields)) = w.engine.made_fields(v.term())
                    && usize::try_from(arm).ok() == Some(variant)
                    && let Some(&field) = fields.get(place)
                    && w.engine.fit(field, result).is_ok()
                {
                    return Ok(Lowered::of(field, part_sort));
                }
                let reads = family.part(arm, place).ok_or(Fault::Misformed)?;
                let read = w.engine.function(reads, &[SolverSort::from(*own)], result);
                Ok(Lowered::of(w.engine.apply(read, &[v.term()])?, part_sort))
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. } => Err(Fault::Misformed.into()),
        }
    }

    /// The sort of the members of a value of it, a list or a set.
    ///
    /// # Errors
    /// It has no meaning, or holds no members.
    pub(crate) fn element(&self) -> Result<Sort<'m, 's>, NoTerm<'m>> {
        match self {
            Encoding::List { of, .. } | Encoding::Set { of, .. } => Ok(Rc::clone(of)),
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. }
            | Encoding::Data { .. } => Err(Fault::Misformed.into()),
        }
    }

    /// The sort of the values held by a map.
    ///
    /// # Errors
    /// It has no meaning, or is no map.
    pub(crate) fn held(&self) -> Result<Sort<'m, 's>, NoTerm<'m>> {
        match self {
            Encoding::Map { held, .. } => Ok(Rc::clone(held)),
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. }
            | Encoding::Data { .. } => Err(Fault::Misformed.into()),
        }
    }

    /// The value of it, an optional, that holds `held`, or holds none. The
    /// present arm is the one of one part, the absent arm the one of none.
    pub(crate) fn optional(
        self: &Rc<Self>,
        w: &mut Solving<'m, '_, 's>,
        held: Option<Lowered<'m, 's>>,
    ) -> Value<'m, 's> {
        match &**self {
            Encoding::Data { family, .. } => {
                let arms = family.arms();
                if arms.len() != 2 {
                    return Err(Fault::Misformed.into());
                }
                // An optional of an optional is that optional.
                if let Some(held) = &held
                    && held.sort().solver(w.engine)? == self.solver(w.engine)?
                {
                    return Ok(held.clone());
                }
                let parts = usize::from(held.is_some());
                let (arm, _) = arms
                    .iter()
                    .copied()
                    .find(|(_, count)| *count == parts)
                    .ok_or(Fault::Misformed)?;
                let made: Vec<Lowered<'m, 's>> = held.into_iter().collect();
                self.make(w, arm, &made)
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Finite { .. }
            | Encoding::Opaque { .. } => Err(Fault::Misformed.into()),
        }
    }

    /// That `v`, a value of it, is of `arm`.
    pub(crate) fn is_arm(
        &self,
        w: &mut Solving<'m, '_, 's>,
        v: &Lowered<'m, 's>,
        arm: ArmAt<'m>,
    ) -> Truth<'m, 's> {
        match self {
            Encoding::Finite { sort, .. } => {
                let at = sort.value(arm.index()).ok_or(Fault::Misformed)?;
                Ok(w.engine.is(v.narrow::<Sx<'s, FinS>>()?, at)?)
            }
            Encoding::Data { sort, family, .. } => {
                if let Some((variant, _)) = w.engine.made_fields(v.term()) {
                    let matches = usize::try_from(arm.index()).ok() == Some(variant);
                    return Ok(w.engine.truth(matches));
                }
                family.is_arm(w.engine, *sort, v.term(), arm.index())
            }
            Encoding::Unmeant(why) => Err(why.clone()),
            Encoding::Truth
            | Encoding::Int
            | Encoding::Ratio
            | Encoding::Text
            | Encoding::List { .. }
            | Encoding::Set { .. }
            | Encoding::Map { .. }
            | Encoding::Opaque { .. } => Err(Fault::Misformed.into()),
        }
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
        match value {
            fair_solve::Value::Bool(holds) => {
                let Encoding::Truth = self else {
                    return Err(Fault::Misformed.into());
                };
                Ok(Some(EvalValue::Truth(*holds)))
            }
            fair_solve::Value::Num(n) => {
                let (Encoding::Int | Encoding::Ratio) = self else {
                    return Err(Fault::Misformed.into());
                };
                Ok(Some(EvalValue::Num(*n)))
            }
            fair_solve::Value::Char(_) => Err(Fault::Misformed.into()),
            fair_solve::Value::Seq(items) => {
                if let Encoding::Text = self {
                    fair_solve::Value::seq_text(items)
                        .map(|text| Some(EvalValue::Text(text.into())))
                        .ok_or_else(|| Fault::Misformed.into())
                } else if let Encoding::List { of, .. } = self {
                    Ok(Self::each_back(of, items, layouts, read)?
                        .map(|each| EvalValue::List(each.into())))
                } else {
                    Err(Fault::Misformed.into())
                }
            }
            fair_solve::Value::Set(items) => {
                let Encoding::Set { of, .. } = self else {
                    return Err(Fault::Misformed.into());
                };
                let each = Self::each_back(of, items, layouts, read)?;
                Ok(each.map(|each| EvalValue::Set(each.into_iter().collect())))
            }
            fair_solve::Value::Map(pairs) => {
                let Encoding::Map { key, held, .. } = self else {
                    return Err(Fault::Misformed.into());
                };
                let mut each = BTreeMap::new();
                for (k, v) in pairs {
                    let k = key.read_back(k, layouts, read)?;
                    let v = held.read_back(v, layouts, read)?;
                    let (Some(k), Some(v)) = (k, v) else {
                        return Ok(None);
                    };
                    each.insert(k, v);
                }
                Ok(Some(EvalValue::Map(each)))
            }
            fair_solve::Value::Fin(index) => {
                let Encoding::Finite { of, .. } = self else {
                    return Err(Fault::Misformed.into());
                };
                let arm = of
                    .arms()
                    .find(|arm| arm.index() == *index)
                    .ok_or_else(|| NoTerm::from(Fault::Misformed))?;
                arm.make(Vec::new())
                    .map(Some)
                    .ok_or_else(|| Fault::Misformed.into())
            }
            fair_solve::Value::Any(_) => {
                let Encoding::Opaque { sort, of } = self else {
                    return Err(Fault::Misformed.into());
                };
                match read {
                    Some(read) => read.opaque(*sort, *of, value),
                    None => Ok(None),
                }
            }
            fair_solve::Value::Data(made) => {
                let Encoding::Data { sort, .. } = self else {
                    return Err(Fault::Misformed.into());
                };
                let shape = layouts
                    .get(sort)
                    .ok_or_else(|| NoTerm::from(Fault::Misformed))?;
                let (arm, parts) = shape
                    .arms()
                    .nth(made.variant)
                    .ok_or_else(|| NoTerm::from(Fault::Misformed))?;
                if parts.len() != made.fields.len() {
                    return Err(Fault::Misformed.into());
                }
                let mut each = Vec::with_capacity(parts.len());
                for ((_, held), one) in parts.iter().zip(&made.fields) {
                    let Some(back) = held.read_back(one, layouts, read)? else {
                        return Ok(None);
                    };
                    each.push(back);
                }
                arm.make(each)
                    .map(Some)
                    .ok_or_else(|| Fault::Misformed.into())
            }
        }
    }

    /// Each of `ones`, of the sort `of`, read back, none where one has no
    /// value.
    fn each_back<'v>(
        of: &Sort<'m, 's>,
        ones: impl IntoIterator<Item = &'v fair_solve::Value>,
        layouts: &DataLayouts<'m, 's>,
        read: Option<&ModelRead<'_, 'm, '_, 's>>,
    ) -> Result<Option<Vec<EvalValue>>, NoTerm<'m>> {
        let mut each = Vec::new();
        for one in ones {
            let Some(value) = of.read_back(one, layouts, read)? else {
                return Ok(None);
            };
            each.push(value);
        }
        Ok(Some(each))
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
        let misformed = || NoTerm::from(Fault::Misformed);
        match self {
            Encoding::Truth => {
                let EvalValue::Truth(holds) = value else {
                    return Err(misformed());
                };
                Ok(Some(fair_solve::Value::Bool(*holds)))
            }
            Encoding::Int | Encoding::Ratio => {
                let EvalValue::Num(n) = value else {
                    return Err(misformed());
                };
                Ok(Some(fair_solve::Value::Num(*n)))
            }
            Encoding::Text => {
                let EvalValue::Text(text) = value else {
                    return Err(misformed());
                };
                Ok(Some(fair_solve::Value::Seq(
                    text.chars().map(fair_solve::Value::Char).collect(),
                )))
            }
            Encoding::List { of, .. } => {
                let EvalValue::List(items) = value else {
                    return Err(misformed());
                };
                let Some(each) = of.each_model(model, layouts, items)? else {
                    return Ok(None);
                };
                Ok(Some(fair_solve::Value::Seq(each)))
            }
            Encoding::Set { of, .. } => {
                let EvalValue::Set(items) = value else {
                    return Err(misformed());
                };
                let Some(each) = of.each_model(model, layouts, items)? else {
                    return Ok(None);
                };
                Ok(Some(fair_solve::Value::Set(
                    each.into_iter().collect::<BTreeSet<_>>(),
                )))
            }
            Encoding::Map { key, held, .. } => {
                let mut each = BTreeMap::new();
                let EvalValue::Map(pairs) = value else {
                    return Err(misformed());
                };
                for (k, v) in pairs {
                    let (Some(k), Some(v)) = (
                        key.model_value(model, layouts, k)?,
                        held.model_value(model, layouts, v)?,
                    ) else {
                        return Ok(None);
                    };
                    each.insert(k, v);
                }
                Ok(Some(fair_solve::Value::Map(each)))
            }
            Encoding::Finite { of, .. } => {
                let arm = of
                    .arm_of(value)
                    .map_err(|why| fair_sema::model::value::ModelNoValue::new(model, why))?
                    .ok_or_else(misformed)?;
                Ok(Some(fair_solve::Value::Fin(arm.index())))
            }
            Encoding::Data { sort, .. } => {
                let shape = layouts.get(sort).ok_or_else(misformed)?;
                let (arm, parts) = shape
                    .arm_of(value)
                    .map_err(|why| fair_sema::model::value::ModelNoValue::new(model, why))?
                    .ok_or_else(misformed)?;
                let mut fields = Vec::with_capacity(parts.len());
                for (part, held) in parts {
                    let Some(field) = held.model_value(model, layouts, part)? else {
                        return Ok(None);
                    };
                    fields.push(field);
                }
                let variant = usize::try_from(arm.index()).map_err(|_| misformed())?;
                Ok(Some(fair_solve::Value::Data(DataValue { variant, fields })))
            }
            Encoding::Opaque { .. } | Encoding::Unmeant(_) => Ok(None),
        }
    }

    /// Each of `items`, of the sort `of`, as the model's value, none where
    /// one has no value.
    fn each_model<'v>(
        &self,
        model: &'m fair_sema::model::Modelled,
        layouts: &DataLayouts<'m, 's>,
        items: impl IntoIterator<Item = &'v EvalValue>,
    ) -> Result<Option<Vec<fair_solve::Value>>, NoTerm<'m>> {
        let mut each = Vec::new();
        for item in items {
            let Some(one) = self.model_value(model, layouts, item)? else {
                return Ok(None);
            };
            each.push(one);
        }
        Ok(Some(each))
    }
}
