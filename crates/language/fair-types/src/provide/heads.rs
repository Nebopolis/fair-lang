//! The constructor of a type that may provide an interface, sealed.

use fair_base::Name;
use fair_lang_base::Diagnosed;

use crate::kind::{Base, TyForm, kinds};
use fair_names::layout::Layouts;
use fair_names::scope::Resolution;
use fair_names::symbols::{AliasId, EnumId, Group as _, RecordId, Sym, Symbols, UnitId};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
enum Heads {
    /// A record, at any type arguments.
    Record(RecordId),
    /// An enum, at any type arguments and of any of its variants.
    Enum(EnumId),
    /// An opaque type.
    Opaque(AliasId),
    /// A scalar std's core declares.
    Base(Base),
    /// A number of a unit.
    Quantity(UnitId),
    /// A list of any type.
    List,
    /// A set of any type.
    Set,
    /// A map of any types.
    Map,
}

/// The constructor of a type that may provide an interface, which reads
/// the provisions of every type it builds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct ProviderHead(Heads);

impl ProviderHead {
    /// The constructor of a type of `kind`, where it is one that may
    /// provide an interface.
    pub(crate) fn of<V>(kind: &TyForm<V>) -> Option<ProviderHead> {
        Some(ProviderHead(match kind {
            TyForm::Record(kinds::RecordOf { of, args: _ }) => Heads::Record(*of),
            TyForm::Enum(kinds::Enum { of, .. }) => Heads::Enum(*of),
            TyForm::Opaque(kinds::OpaqueTy(of)) => Heads::Opaque(*of),
            TyForm::Base(kinds::BaseOf(base)) => Heads::Base(*base),
            TyForm::Quantity(kinds::QuantityOf(unit)) => Heads::Quantity(*unit),
            TyForm::Listed(kinds::ListedOf { kind, .. }) if kind.is_set() => Heads::Set,
            TyForm::Listed(_) => Heads::List,
            TyForm::Map(_) => Heads::Map,
            TyForm::Arm(kinds::ArmOf(_))
            | TyForm::None(_)
            | TyForm::Optional(kinds::Optional(_))
            | TyForm::Tuple(_)
            | TyForm::Sum(kinds::Sum(_))
            | TyForm::Param(kinds::Param { .. })
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_)) => return None,
        }))
    }

    /// The declaration of the type, none where std's core builds it.
    pub(crate) fn declared(self) -> Option<Sym> {
        match self.0 {
            Heads::Record(of) => Some(of.symbol()),
            Heads::Enum(of) => Some(of.symbol()),
            Heads::Opaque(of) => Some(of.symbol()),
            Heads::Base(_) | Heads::Quantity(_) | Heads::List | Heads::Set | Heads::Map => None,
        }
    }

    /// What holds a field `name` of a value of the type: the record, or
    /// the first variant of the enum that carries one.
    pub(crate) fn field_named(
        self,
        name: &Name,
        layouts: &Layouts,
        symbols: &Symbols,
    ) -> Option<Sym> {
        match self.0 {
            Heads::Record(record) => {
                matches!(layouts.field(record, name), Resolution::Is(_)).then(|| record.symbol())
            }
            Heads::Enum(of) => (symbols.variants(of).iter()).find_map(|variant| {
                (layouts.payload_field(*variant, name)).map(|_| variant.symbol())
            }),
            Heads::Opaque(_)
            | Heads::Base(_)
            | Heads::Quantity(_)
            | Heads::List
            | Heads::Set
            | Heads::Map => None,
        }
    }
}
