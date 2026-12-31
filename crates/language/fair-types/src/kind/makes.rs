//! Making a type from its parts: the one place that gives each form its one shape. An open table
//! takes a type in, and the readers of a finished one note it beside what the table holds.

use std::cmp::Ordering;
use std::convert::Infallible;

use fair_base::Parts as _;
use fair_lang_base::{MapAll, MapVar};

use super::{NoVar, Solved, TyForm, TyId, TyVar, TypeMint, Types, kinds};
use crate::asks::TypeFrame;
use fair_core_ids::{MapStageId, StageId};
use fair_names::symbols::{InterfaceId, TypeParamId};

/// Where a type is made.
pub(crate) trait Makes<V: TyVar>: Sized {
    /// The types it makes one from.
    fn table(&self) -> &Types<V>;

    /// The type `kind`, which has its one shape.
    fn intern(&mut self, kind: TyForm<V>) -> TyId<V>;

    /// The type `kind`, or the first of its parts that is an error: an
    /// error takes the place of what holds it, so no type that is not an
    /// error holds one.
    fn built(&mut self, kind: TyForm<V>) -> TyId<V> {
        let parts: Vec<TyId<V>> = kind.all_parts();
        let table = self.table();
        let error = parts.into_iter().find(|part| table.kind(*part).is_error());
        error.unwrap_or_else(|| self.intern(kind))
    }

    /// The type of `none`.
    fn none(&mut self) -> TyId<V> {
        self.intern(TyForm::None(kinds::NoneOf))
    }

    /// `of?`. An optional and `none` are optional already, and so is a
    /// refinement of one.
    fn optional(&mut self, of: TyId<V>) -> TyId<V> {
        match self.table().bare(of) {
            TyForm::Optional(_) | TyForm::None(_) | TyForm::Error(_) => of,
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_) => self.intern(TyForm::Optional(kinds::Optional(of))),
        }
    }

    /// The sum of `arms`: flat, each arm once, the arm itself when one
    /// is left. An optional arm or `none` makes the whole optional, and an
    /// arm that is an error is the sum.
    fn sum(&mut self, arms: impl IntoIterator<Item = TyId<V>>) -> TyId<V> {
        let table = self.table();
        let mut flat: Vec<TyId<V>> = Vec::new();
        let mut optional = false;
        let mut open: Vec<TyId<V>> = arms.into_iter().collect();
        open.reverse();
        while let Some(arm) = open.pop() {
            match table.kind(arm) {
                TyForm::Error(_) => return arm,
                TyForm::Sum(kinds::Sum(inner)) => open.extend(inner.iter().rev().copied()),
                TyForm::Optional(kinds::Optional(inner)) => {
                    optional = true;
                    open.push(*inner);
                }
                TyForm::None(_) => optional = true,
                TyForm::Base(_)
                | TyForm::Quantity(_)
                | TyForm::Opaque(_)
                | TyForm::Record(_)
                | TyForm::Enum(_)
                | TyForm::Arm(_)
                | TyForm::Listed(_)
                | TyForm::Map(_)
                | TyForm::Tuple(_)
                | TyForm::Param(_)
                | TyForm::Refined(_)
                | TyForm::Ref(_)
                | TyForm::Met(_)
                | TyForm::Var(_) => flat.push(arm),
            }
        }
        flat.sort_unstable_by(|a, b| table.in_order(*a, *b));
        flat.dedup();
        let whole = match flat[..] {
            [] => return self.none(),
            [one] => one,
            [_, _, ..] => self.intern(TyForm::Sum(kinds::Sum(flat.into()))),
        };
        if optional {
            self.optional(whole)
        } else {
            whole
        }
    }

    /// The interface `of` with `args`, one for each of its parameters.
    fn interface(&mut self, of: InterfaceId, args: Vec<TyId<V>>) -> TyId<V> {
        self.built(TyForm::Met(kinds::Met([(of, args.into())].into())))
    }

    /// The meet of `arms`, each an interface or a meet of them: in the
    /// order of their ids, each once, and one arm alone where only one is
    /// left. The caller has left out each arm another arm includes.
    fn meet(&mut self, arms: impl IntoIterator<Item = TyId<V>>) -> TyId<V> {
        let table = self.table();
        let mut flat: Vec<(InterfaceId, Box<[TyId<V>]>)> = Vec::new();
        for arm in arms {
            match table.kind(arm) {
                TyForm::Met(kinds::Met(inner)) => flat.extend(inner.iter().cloned()),
                TyForm::Error(_)
                | TyForm::Base(_)
                | TyForm::Quantity(_)
                | TyForm::Opaque(_)
                | TyForm::Record(_)
                | TyForm::Enum(_)
                | TyForm::Arm(_)
                | TyForm::None(_)
                | TyForm::Optional(_)
                | TyForm::Listed(_)
                | TyForm::Map(_)
                | TyForm::Tuple(_)
                | TyForm::Sum(_)
                | TyForm::Param(_)
                | TyForm::Refined(_)
                | TyForm::Ref(_)
                | TyForm::Var(_) => return arm,
            }
        }
        flat.sort_by(|(a, with), (b, of)| a.cmp(b).then_with(|| table.each_in_order(with, of)));
        flat.dedup();
        // Each arm is a type of its own before the meet that holds it.
        for (of, args) in &flat {
            self.interface(*of, args.to_vec());
        }
        self.built(TyForm::Met(kinds::Met(flat.into())))
    }

    /// The type `kind` is, in the one shape of its form.
    fn make(&mut self, kind: TyForm<V>) -> TyId<V> {
        match kind {
            TyForm::Optional(kinds::Optional(of)) => self.optional(of),
            TyForm::Sum(kinds::Sum(arms)) => self.sum(arms.into_vec()),
            TyForm::Met(kinds::Met(arms)) => {
                let each: Vec<TyId<V>> = (arms.into_vec().into_iter())
                    .map(|(of, args)| self.interface(of, args.into_vec()))
                    .collect();
                match each[..] {
                    [one] => one,
                    _ => self.meet(each),
                }
            }
            form @ (TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Var(_)
            | TyForm::Error(_)) => self.built(form),
        }
    }

    /// `ty` with each type parameter and variable replaced by what
    /// `leaf` says stands for it.
    fn rebuild_leaves(&mut self, ty: TyId<V>, leaf: &impl TyLeaf<V, Self>) -> TyId<V> {
        let kind = self.table().kind(ty).clone();
        let met = match &kind {
            TyForm::Param(kinds::Param::Given(param)) => Some(Leaf::Param(*param)),
            TyForm::Var(kinds::Var(var)) => Some(Leaf::Var(var.clone())),
            _ => None,
        };
        if let Some(met) = met {
            return leaf.leaf(self, met).unwrap_or(ty);
        }
        let kind = kind.map_parts(&mut Rebuilding { types: self, leaf });
        self.make(kind)
    }

    /// `ty` with each of `params` replaced by the type of `args` at its place.
    fn subst(&mut self, ty: TyId<V>, params: &[TypeParamId], args: &[TyId<V>]) -> TyId<V> {
        if params.is_empty() {
            return ty;
        }
        let outer = None;
        self.rebuild_leaves(
            ty,
            &TypeFrame {
                params,
                args,
                outer,
            },
        )
    }
}

impl<V: TyVar> Makes<V> for Types<V> {
    fn table(&self) -> &Types<V> {
        self
    }

    fn intern(&mut self, kind: TyForm<V>) -> TyId<V> {
        if let Some(known) = self.known(&kind) {
            return known;
        }
        // A type made of one that a reader noted would be read in no layer over this.
        assert!(
            self.0.own().noted.is_empty(),
            "a table that is read is built no more"
        );
        let id = StageId::mint(TypeMint::TOKEN, &mut self.0.own_mut().kinds, kind.clone());
        self.0.own_mut().index.insert(kind, id);
        id
    }
}

impl Makes<NoVar> for &Types {
    fn table(&self) -> &Types {
        self
    }

    fn intern(&mut self, kind: TyForm) -> TyId {
        self.known(&kind)
            .unwrap_or_else(|| StageId::note(TypeMint::TOKEN, &self.0.own().noted, kind))
    }
}

impl<V: TyVar> Types<V> {
    /// The order of two types: the kept ones as they were built, then the
    /// noted ones by what they are, so that it never turns on which of
    /// them a reader asked first. The order of their ids does.
    #[must_use]
    pub fn in_order(&self, a: TyId<V>, b: TyId<V>) -> Ordering {
        let noted = |ty: TyId<V>| ty.id(TypeMint::TOKEN).is_noted();
        if a == b || !noted(a) || !noted(b) {
            return a.cmp(&b);
        }
        let (one, other) = (self.kind(a), self.kind(b));
        let blank = |kind: &TyForm<V>| kind.map_parts(&mut Blank(a));
        blank(one).cmp(&blank(other)).then_with(|| {
            let (one, other): (Vec<TyId<V>>, Vec<TyId<V>>) = (one.all_parts(), other.all_parts());
            self.each_in_order(&one, &other)
        })
    }

    /// What each type parameter that `written` names stands for where a
    /// value of it is one of `read`, by their one form. A parameter in a
    /// sum is left out: more than one arm may stand for it.
    #[must_use]
    pub fn stands_for(&self, written: TyId<V>, read: TyId<V>) -> Vec<(TypeParamId, TyId<V>)> {
        let mut given: Vec<(TypeParamId, TyId<V>)> = Vec::new();
        let mut open = vec![(written, read)];
        while let Some((written, read)) = open.pop() {
            if let Some(param) = self.ty(written).as_param() {
                if given.iter().all(|(known, _)| *known != param) {
                    given.push((param, read));
                }
                continue;
            }
            open.extend(self.parts_beside(written, read).into_iter().flatten());
        }
        given
    }

    /// Each part of `a` with that of `b` in its place, where the two are of one form under their
    /// refinements, whatever their parts are: two lists, or one record at two types. A sum is of
    /// no form of its own.
    #[must_use]
    pub fn parts_beside(&self, a: TyId<V>, b: TyId<V>) -> Option<Vec<(TyId<V>, TyId<V>)>> {
        let (one, other) = (self.bare(a), self.bare(b));
        let is_one_form = match (one, other) {
            (TyForm::Enum(one), TyForm::Enum(other)) => one.of == other.of,
            (TyForm::Sum(_), _) => false,
            _ => one.map_parts(&mut Blank(b)) == other.map_parts(&mut Blank(b)),
        };
        let (one, other): (Vec<_>, Vec<_>) = (one.all_parts(), other.all_parts());
        is_one_form.then(|| one.into_iter().zip(other).collect())
    }

    /// The order of two runs of types, by the first that differ.
    fn each_in_order(&self, a: &[TyId<V>], b: &[TyId<V>]) -> Ordering {
        let differ = a.iter().zip(b).map(|(a, b)| self.in_order(*a, *b));
        let differ = differ.into_iter().find(|order| order.is_ne());
        differ.unwrap_or_else(|| a.len().cmp(&b.len()))
    }
}

/// Puts one type in the place of each part, which leaves a type's own form.
struct Blank<V>(TyId<V>);

impl<V: TyVar> MapStageId<Types<V>, TyForm<V>> for Blank<V> {
    type ToC = Types<V>;
    type ToK = TyForm<V>;
    type Err = Infallible;

    fn id(&mut self, _: TyId<V>) -> Result<TyId<V>, Infallible> {
        Ok(self.0)
    }
}

impl<V: TyVar> MapVar<V, V> for Blank<V> {
    type Err = Infallible;

    fn var(&mut self, var: &V) -> Result<V, Infallible> {
        Ok(var.clone())
    }
}

/// A leaf of a type that is rebuilt: a type parameter or a variable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Leaf<V> {
    /// A type parameter where its declaration reads it.
    Param(TypeParamId),
    /// A variable.
    Var(V),
}

/// What stands for a type parameter or a variable where a type is built
/// again in `M`.
pub(crate) trait TyLeaf<V: TyVar, M> {
    /// What stands for the parameter or variable met, where something does.
    fn leaf(&self, types: &mut M, leaf: Leaf<V>) -> Option<TyId<V>>;
}

/// The leaves of a type solved by `Solved`: variables only.
pub(super) struct Solving<'s, S>(pub(super) &'s S);

impl<V: TyVar, S: Solved<V>> TyLeaf<V, Types<V>> for Solving<'_, S> {
    fn leaf(&self, types: &mut Types<V>, leaf: Leaf<V>) -> Option<TyId<V>> {
        match leaf {
            Leaf::Var(var) => self.0.solved(types, var),
            Leaf::Param(_) => None,
        }
    }
}

/// Builds each part of a type again with what `leaf` says stands for a
/// type parameter or a variable.
struct Rebuilding<'t, 'l, M, L> {
    types: &'t mut M,
    leaf: &'l L,
}

impl<V: TyVar, M: Makes<V>, L: TyLeaf<V, M>> MapStageId<Types<V>, TyForm<V>>
    for Rebuilding<'_, '_, M, L>
{
    type ToC = Types<V>;
    type ToK = TyForm<V>;
    type Err = Infallible;

    fn id(&mut self, id: TyId<V>) -> Result<TyId<V>, Infallible> {
        Ok(self.types.rebuild_leaves(id, self.leaf))
    }
}

impl<V: TyVar, M, L> MapVar<V, V> for Rebuilding<'_, '_, M, L> {
    type Err = Infallible;

    fn var(&mut self, var: &V) -> Result<V, Infallible> {
        Ok(var.clone())
    }
}
