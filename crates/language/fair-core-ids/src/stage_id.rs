//! The core's standard id: an entry of the table its container keeps,
//! minted only by that container.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use fair_base::{Leaf, Parts, Text};
use fair_lang_base::{Arena, Carried, Diagnosed, Diags, Fixed, Id, MapParts, Noted, Table};

/// An entry `K` of the arena its container `C` keeps: the arena's own id,
/// typed by the container's type. It has no public constructor: only
/// `C`'s crate, which holds `C::Mint`, can mint or unwrap one, so an id read
/// against another container's type fails to compile.
pub struct StageId<C, K> {
    id: Id<K>,
    of: PhantomData<fn() -> C>,
}

impl<C, K> Clone for StageId<C, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C, K> Copy for StageId<C, K> {}

impl<C, K> PartialEq for StageId<C, K> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<C, K> Eq for StageId<C, K> {}

/// Ordered by place, as `Id` is: a container's ids in the order minted.
impl<C, K> PartialOrd for StageId<C, K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<C, K> Ord for StageId<C, K> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

impl<C, K> Hash for StageId<C, K> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl<C, K> fmt::Debug for StageId<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StageId({})", self.id.index())
    }
}

/// An id holds no diagnostic.
impl<C, K> Diagnosed for StageId<C, K> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

/// An id of a table whose rows are the same in every version holds no part,
/// as `Id` does.
impl<C, K: Table<Ids = Fixed>> Text for StageId<C, K> {}
impl<C, K: Table<Ids = Fixed>> Leaf for StageId<C, K> {}

/// What a [`StageId`] of a carried table is among parts of the kind `P`:
/// itself where `P` is its own id, and nothing where `P` is a part of
/// another kind.
pub trait StagePart<C, P>: Sized {
    /// Gives `id` to `each` where it is a part of the kind `P`.
    fn part(id: StageId<C, Self>, each: &mut dyn FnMut(P));
}

impl<C, K> StagePart<C, StageId<C, K>> for K {
    fn part(id: StageId<C, K>, each: &mut dyn FnMut(StageId<C, K>)) {
        each(id);
    }
}

/// How the walk of parts of the kind `P` meets a [`StageId`] of `K` in `C`.
pub(crate) trait WalkStageIds<C, K, P> {
    /// Gives `id` to `each` where it is a part of the kind `P`.
    fn walk(id: StageId<C, K>, each: &mut dyn FnMut(P));
}

impl<C, K, P> WalkStageIds<C, K, P> for Fixed {
    fn walk(_: StageId<C, K>, _: &mut dyn FnMut(P)) {}
}

impl<C, K: StagePart<C, P>, P> WalkStageIds<C, K, P> for Carried {
    fn walk(id: StageId<C, K>, each: &mut dyn FnMut(P)) {
        K::part(id, each);
    }
}

impl<C, P, K: Table<Ids: WalkStageIds<C, K, P>>> Parts<P> for StageId<C, K> {
    fn parts(&self, each: &mut dyn FnMut(P)) {
        K::Ids::walk(*self, each);
    }
}

/// A mapper that carries [`StageId`]s of `K` in `C` to [`StageId`]s of
/// another container and table.
pub trait MapStageId<C, K> {
    /// The container the mapped id belongs to.
    type ToC;
    /// The table the mapped id names an entry of.
    type ToK;
    /// What an id that does not carry over gives.
    type Err;

    /// The id in the other container of what `id` names.
    ///
    /// # Errors
    /// What `id` names does not carry over.
    fn id(&mut self, id: StageId<C, K>) -> Result<StageId<Self::ToC, Self::ToK>, Self::Err>;
}

/// How a map with the mapper `M` and the error `E` carries a [`StageId`] of
/// `K` in `C`.
pub trait MapStageIds<C, K, M: ?Sized, E> {
    /// The container the mapped id belongs to.
    type ToC;
    /// The table the mapped id names an entry of.
    type ToK;

    /// The id in the other version.
    ///
    /// # Errors
    /// The mapper's error, as `E`.
    fn map(id: StageId<C, K>, by: &mut M) -> Result<StageId<Self::ToC, Self::ToK>, E>;
}

impl<C, K, M: ?Sized, E> MapStageIds<C, K, M, E> for Fixed {
    type ToC = C;
    type ToK = K;

    fn map(id: StageId<C, K>, _: &mut M) -> Result<StageId<C, K>, E> {
        Ok(id)
    }
}

impl<C, K, M: MapStageId<C, K> + ?Sized, E: From<M::Err>> MapStageIds<C, K, M, E> for Carried {
    type ToC = M::ToC;
    type ToK = M::ToK;

    fn map(id: StageId<C, K>, by: &mut M) -> Result<StageId<M::ToC, M::ToK>, E> {
        by.id(id).map_err(E::from)
    }
}

impl<W, M: ?Sized, E, C, K: Table<Ids: MapStageIds<C, K, M, E>>> MapParts<W, M, E>
    for StageId<C, K>
{
    type Out =
        StageId<<K::Ids as MapStageIds<C, K, M, E>>::ToC, <K::Ids as MapStageIds<C, K, M, E>>::ToK>;

    fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E> {
        K::Ids::map(*self, by)
    }
}

/// Binds a container `Self` to its crate's minting token [`Mints::Mint`]:
/// the one capability that mints or unwraps [`StageId<Self, K>`]. Because
/// `Self` is the container, the orphan rule keeps every impl in `Self`'s own
/// crate, and because `Mint` is an unconstructible token outside that crate,
/// no external crate can mint or unwrap ids.
///
/// ```compile_fail
/// use fair_core_ids::{Mints, StageId};
/// use fair_lang_base::Arena;
///
/// pub struct Owned;
/// pub struct Token(());
/// impl Mints<u32> for Owned {
///     type Mint = Token;
/// }
///
/// mod outside {
///     use super::{Owned, Token};
///     use fair_core_ids::StageId;
///     use fair_lang_base::Arena;
///
///     pub fn forge(arena: &mut Arena<u32>) -> StageId<Owned, u32> {
///         // `Token`'s field is private, so outside code cannot mint an id.
///         StageId::<Owned, u32>::mint(Token(()), arena, 1)
///     }
/// }
/// ```
pub trait Mints<K>: Sized {
    /// Capability token owned by `Self`'s crate, required to mint or unwrap
    /// [`StageId<Self, K>`].
    type Mint;
}

impl<C: Mints<K>, K> StageId<C, K> {
    /// Stores `entry` in `arena` and returns its container-branded id.
    #[must_use]
    pub fn mint(_: C::Mint, arena: &mut Arena<K>, entry: K) -> StageId<C, K> {
        StageId {
            id: arena.alloc(entry),
            of: PhantomData,
        }
    }

    /// The container-branded id of `entry` among the entries its readers
    /// noted beside a finished container.
    #[must_use]
    pub fn note(_: C::Mint, beside: &Noted<K>, entry: K) -> StageId<C, K>
    where
        K: Ord + Clone,
    {
        StageId {
            id: beside.note(entry),
            of: PhantomData,
        }
    }

    /// The container-branded id of `entry`, where a reader noted it.
    #[must_use]
    pub fn noted(_: C::Mint, beside: &Noted<K>, entry: &K) -> Option<StageId<C, K>>
    where
        K: Ord + Clone,
    {
        let id = beside.known(entry)?;
        Some(StageId {
            id,
            of: PhantomData,
        })
    }

    /// The id in this container's arena, for `C`'s own crate (gated by `C::Mint`).
    #[must_use]
    pub fn id(self, _: C::Mint) -> Id<K> {
        self.id
    }

    /// Yields every id currently allocated in `arena`, branded for `C`, in
    /// allocation order.
    pub fn arena_ids(
        _: C::Mint,
        arena: &Arena<K>,
    ) -> impl Iterator<Item = StageId<C, K>> + use<C, K> {
        arena.ids().map(|id| StageId {
            id,
            of: PhantomData,
        })
    }
}
