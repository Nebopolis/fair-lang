//! The one walk through spreads and includes. A spread or an include names
//! its holder, so no step's head depends on the type arguments, and the
//! walk carries them as frames, making no type. `fit` reads a type in the
//! frames; a builder or a finished table rebuilds the reached holder's
//! arguments through them.

use fair_syntax::NodeRef;

use fair_names::layout::{LaidOut, LayoutMember};
use fair_names::symbols::{FieldId, InterfaceId, RecordId, Symbols, TypeParamId};

use crate::Signatures;
use crate::asks::TypeFrame;
use crate::kind::{NoVar, Ty, TyForm, TyId, TyVar, Types, kinds};

/// A kind of holder a type names by its head: the holder and its type
/// arguments, where the type is one of the holder's kind.
pub trait Headed: LaidOut {
    /// It and its type arguments, where `ty` is a type of its kind.
    fn headed<V: TyVar>(ty: Ty<'_, V>) -> Option<(Self, &[TyId<V>])>;
}

impl Headed for RecordId {
    fn headed<V: TyVar>(ty: Ty<'_, V>) -> Option<(RecordId, &[TyId<V>])> {
        todo!()
    }
}

impl Headed for InterfaceId {
    fn headed<V: TyVar>(ty: Ty<'_, V>) -> Option<(InterfaceId, &[TyId<V>])> {
        todo!()
    }
}

/// A holder a walk passes after the first, with what reached it.
struct Step<H, V> {
    holder: H,
    /// Its type arguments, as the holder before it wrote them.
    args: Box<[TyId<V>]>,
    /// The spread or include that reached it, as written.
    by: TyId<V>,
}

/// The holders a walk passes, from the one it starts at to the one it
/// reaches: the one carrier of type arguments through spreads and
/// includes.
pub(crate) struct Frames<H, V = NoVar> {
    start: H,
    /// The first holder's type arguments, as its reader gives them.
    args: Box<[TyId<V>]>,
    steps: Vec<Step<H, V>>,
}

impl<H: LaidOut, V> Frames<H, V> {
    /// The holder reached.
    pub(crate) fn holder(&self) -> H {
        todo!()
    }

    /// The reached holder's type arguments, as the holder before it wrote
    /// them.
    pub(crate) fn given(&self) -> &[TyId<V>] {
        todo!()
    }

    /// What `with` gives for the spread or include that reached the
    /// holder, read in the frames of the holders before it over `outer`:
    /// a reading that makes no type. None for a walk of no step.
    pub(crate) fn framed<R>(
        &self,
        symbols: &Symbols,
        outer: Option<&TypeFrame<'_, V>>,
        with: impl FnOnce(TyId<V>, &TypeFrame<'_, V>) -> R,
    ) -> Option<R> {
        todo!()
    }

    /// What `with` gives for the last of `steps`, each read in the frame
    /// of the holder before it, the first in `frame`.
    fn stepped<R>(
        steps: &[Step<H, V>],
        symbols: &Symbols,
        frame: &TypeFrame<'_, V>,
        with: impl FnOnce(TyId<V>, &TypeFrame<'_, V>) -> R,
    ) -> Option<R> {
        todo!()
    }
}

/// An outcome: what a walk reaches. Each caller acts on every variant.
pub(crate) enum Arrived<H, V = NoVar> {
    /// A holder, with the frames on the way.
    Holder(Frames<H, V>),
    /// A spread or an include whose type is no holder of its kind, as an
    /// error is.
    Other(TyId<V>),
    /// A spread or an include whose type is not yet read.
    Unread,
}

impl<V: TyVar> Types<V> {
    /// The one walk: from `of` at `args`, through each of `through`, each
    /// read where `written` gives its type and headed as written. A
    /// builder and a finished table walk alike.
    pub(crate) fn reach<H: LaidOut + Headed>(
        &self,
        written: impl Fn(NodeRef) -> Option<TyId>,
        (of, args): (H, &[TyId<V>]),
        through: &[NodeRef],
    ) -> Arrived<H, V> {
        todo!()
    }
}

/// A table types are rebuilt in through frames: a builder makes each type
/// it is asked, and a finished table finds only the types it holds.
pub(crate) trait Substitutes<V: TyVar> {
    /// What it gives where it holds no type asked.
    type Lacks;

    /// The table.
    fn table(&self) -> &Types<V>;

    /// `ty` with each of `params` replaced by the type of `args` at its place.
    fn substituted(
        &mut self,
        ty: TyId<V>,
        params: &[TypeParamId],
        args: &[TyId<V>],
    ) -> Result<TyId<V>, Self::Lacks>;

    /// The reached holder's type arguments, rebuilt from the first frame
    /// on: the one order in which a builder makes types and a finished
    /// table finds them.
    fn given<H: LaidOut>(
        &mut self,
        symbols: &Symbols,
        frames: &Frames<H, V>,
    ) -> Result<Vec<TyId<V>>, Self::Lacks> {
        todo!()
    }

    /// `stated`, the type a field's own line states, read of a value of
    /// `holder`: through the spreads of the record's layout, whose
    /// `member` of the field is asked, at an enum's own arguments, and
    /// as stated for any other holder.
    fn field_read<'m>(
        &mut self,
        sigs: Signatures<'_>,
        holder: TyId<V>,
        stated: TyId<V>,
        member: impl FnOnce(RecordId) -> Result<&'m LayoutMember<FieldId, RecordId>, Self::Lacks>,
    ) -> Result<TyId<V>, Self::Lacks> {
        todo!()
    }

    /// `stated`, the type `member`'s own line states, read of a value of
    /// the record `of` with the type arguments `args`: the arguments the
    /// spreads on the way give the record it takes from, then `stated`
    /// read at them.
    fn through_spreads(
        &mut self,
        sigs: Signatures<'_>,
        (of, args): (RecordId, &[TyId<V>]),
        through: &[NodeRef],
        stated: TyId<V>,
    ) -> Result<TyId<V>, Self::Lacks> {
        todo!()
    }
}
