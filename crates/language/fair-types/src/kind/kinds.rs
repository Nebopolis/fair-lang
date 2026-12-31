//! The forms of a type, one type each. Each form's fields are public: a
//! reader reads a part by its field.

use fair_base::Parts;
use fair_lang_base::{Diagnosed, Leaf, MapParts, Reported};
use fair_syntax::CollectionKind;

use super::{Base, EnumHeld, NoVar, TyId};
use crate::asks::RefineId;
use fair_names::symbols::{AliasId, EnumId, InterfaceId, RecordId, TypeParamId, UnitId, VariantId};

/// A type std's core declares.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct BaseOf(pub Base);

/// A number of a unit, held in the unit its unit counts in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct QuantityOf(pub UnitId);

/// An opaque type: its values are made only by functions, and two are
/// equal or not with nothing else known of them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct OpaqueTy(pub AliasId);

/// A record with a type for each of its parameters.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct RecordOf<V = NoVar> {
    /// The record.
    pub of: RecordId,
    /// Its type arguments.
    pub args: Box<[TyId<V>]>,
}

/// An enum with a type for each of its parameters, or some of its variants.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Enum<V = NoVar> {
    /// The enum.
    pub of: EnumId,
    /// Its type arguments.
    pub args: Box<[TyId<V>]>,
    /// The variants it holds.
    pub held: EnumHeld,
}

/// A variant an op's result writes in place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct ArmOf(pub VariantId);

/// The type of `none` alone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct NoneOf;

/// `T?`. What it holds is no optional, no `none` and no error.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Optional<V = NoVar>(pub TyId<V>);

/// `list[T]` or `set[T]`, which the walks name together.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct ListedOf<V = NoVar> {
    /// List or set.
    pub kind: CollectionKind,
    /// The member type.
    pub of: TyId<V>,
}

/// `map[K, V]`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Map<V = NoVar> {
    /// The key type.
    pub key: TyId<V>,
    /// The value type.
    pub value: TyId<V>,
}

/// `(A, B, ...)`: a fixed-arity tuple of two or more element types.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Tuple<V = NoVar>(pub Box<[TyId<V>]>);

/// Two or more arms in the order of their ids, each once, none a sum, an
/// optional, `none` or an error.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Sum<V = NoVar>(pub Box<[TyId<V>]>);

/// A type parameter where its declaration reads it, or what it is there where no use says.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum Param {
    /// What a use gives it.
    Given(TypeParamId),
    /// A type of its own, which no use gives another.
    Own(TypeParamId),
    /// The one type of every parameter that nothing at a call shows.
    Unshown,
}

impl Param {
    /// The parameter, where it is of one.
    #[must_use]
    pub const fn of(self) -> Option<TypeParamId> {
        match self {
            Param::Given(of) | Param::Own(of) => Some(of),
            Param::Unshown => None,
        }
    }
}

/// `(T where P)`: the values of the type its refinement holds of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Refined<V = NoVar> {
    /// What is refined.
    pub of: TyId<V>,
    /// The refinement.
    pub by: RefineId,
}

/// One interface, or the meet of two or more in the order of their ids,
/// none of which includes another: the values of every type that provides
/// all of them, each with a type for each of its parameters.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub struct Met<V = NoVar>(pub Arms<V>);

/// Each interface of a meet, with its arguments.
type Arms<V> = Box<[(InterfaceId, Box<[TyId<V>]>)]>;

/// A type not yet known.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
#[parts(version = V)]
pub struct Var<V>(pub V);

/// No type: the error that says why is its own.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct Error(pub Reported);
