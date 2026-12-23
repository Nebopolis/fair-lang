//! What each kind of declaration states, in the shape its kind states it, and
//! the table each declaration that states one is held in. Names owns the
//! kinds (`with_kinds!`); this is types' column of them.

use std::collections::BTreeMap;

use fair_lang_base::Diagnosed;
use fair_names::symbols::{
    AliasId, AnswerId, BindId, ComponentId, ConstId, EachId, EffectId, EnumId, FieldId, FnId,
    FormNameId, InterfaceId, MachineId, MethodId, ModuleId, OpId, ParamId, ProvisionId, RangedId,
    RecordId, RuleId, SectionId, SubsetId, SymView, TypeParamId, UnitId, ValueId, VarId, VariantId,
};
use fair_names::with_kinds;

use crate::kind::TyId;
use crate::{
    AnswerSig, FnSig, MachineSig, MethodSig, OpSig, ProvisionSig, Signatures, Unsigned, ValueSig,
};

/// A kind's column of signatures: the shape of what its declarations state,
/// [`Unsigned`] for a kind that states none, and the table holding them in
/// [`SigTables`].
pub(crate) trait Stating: SymView {
    /// The shape of what a declaration of the kind states.
    type Sig;
    /// The table stored in [`SigTables`] for this kind (`()` when unsigned).
    type Table: Clone + std::fmt::Debug + Default + Diagnosed;
}

/// A kind's storage slot inside [`SigTables`], generated from `with_kinds!`.
pub(crate) trait Storage: Stating {
    /// The kind's slot.
    fn slot(tables: &SigTables) -> &Self::Table;
    /// The kind's slot, to add to.
    fn slot_mut(tables: &mut SigTables) -> &mut Self::Table;
}

/// A kind whose declarations state a signature, each held in the kind's
/// own table of [`SigTables`].
pub trait Signs: SymView {
    /// The shape of what a declaration of the kind states.
    type Sig;

    /// What `of` states, where a stage has stated it.
    fn stated(signatures: Signatures<'_>, of: Self) -> Option<&Self::Sig>;
}

/// A kind's own table of what its declarations state. Reached only through
/// `Sigs`, so a table is read and written only by its own kind's view.
pub(crate) trait SignTable: SymView {
    /// The shape of what a declaration of the kind states.
    type Sig;

    /// The kind's table.
    fn table(tables: &SigTables) -> &BTreeMap<Self, Self::Sig>;

    /// The kind's table, to add to.
    fn table_mut(tables: &mut SigTables) -> &mut BTreeMap<Self, Self::Sig>;
}

/// Generates [`SigTables`] and each kind's [`Storage`] impl directly from
/// names' `with_kinds!` row. Adding a kind to `with_kinds!` fails to compile
/// until it states a [`Stating`] impl below.
macro_rules! sig_tables {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        /// What each declaration of a kind that states a signature states,
        /// in the kind's own table.
        #[derive(Clone, Debug, Default, Diagnosed)]
        pub(crate) struct SigTables {
            $( $as: <$view as Stating>::Table, )*
        }

        $(
            impl Storage for $view {
                fn slot(tables: &SigTables) -> &Self::Table {
                    &tables.$as
                }

                fn slot_mut(tables: &mut SigTables) -> &mut Self::Table {
                    &mut tables.$as
                }
            }
        )*
    };
}

with_kinds!(sig_tables);

/// Kinds whose declarations state a whole signature exposed through [`Signs`].
macro_rules! signed {
    ($( $view:ident => $sig:ty ),* $(,)?) => {
        $(
            impl Stating for $view {
                type Sig = $sig;
                type Table = BTreeMap<$view, $sig>;
            }

            impl Signs for $view {
                type Sig = $sig;

                fn stated(signatures: Signatures<'_>, of: $view) -> Option<&$sig> {
                    signatures.sigs.get(of)
                }
            }

            impl SignTable for $view {
                type Sig = $sig;

                fn table(tables: &SigTables) -> &BTreeMap<$view, $sig> {
                    <Self as Storage>::slot(tables)
                }

                fn table_mut(tables: &mut SigTables) -> &mut BTreeMap<$view, $sig> {
                    <Self as Storage>::slot_mut(tables)
                }
            }
        )*
    };
}

/// Kinds whose declarations state no signature.
macro_rules! unsigned {
    ($( $view:ident ),* $(,)?) => {
        $(
            impl Stating for $view {
                type Sig = Unsigned;
                type Table = ();
            }
        )*
    };
}

signed!(
    FieldId => TyId,
    AliasId => TyId,
    UnitId => TyId,
    ConstId => TyId,
    VarId => TyId,
    FnId => FnSig,
    EffectId => FnSig,
    MethodId => MethodSig,
    MachineId => MachineSig,
    OpId => OpSig,
    ProvisionId => ProvisionSig,
    AnswerId => AnswerSig,
    ParamId => TyId,
    EachId => TyId,
);

impl Stating for ValueId {
    type Sig = ValueSig;
    type Table = BTreeMap<ValueId, ValueSig>;
}

impl SignTable for ValueId {
    type Sig = ValueSig;

    fn table(tables: &SigTables) -> &BTreeMap<ValueId, ValueSig> {
        <Self as Storage>::slot(tables)
    }

    fn table_mut(tables: &mut SigTables) -> &mut BTreeMap<ValueId, ValueSig> {
        <Self as Storage>::slot_mut(tables)
    }
}

unsigned!(
    ModuleId,
    SectionId,
    RecordId,
    EnumId,
    VariantId,
    SubsetId,
    RuleId,
    InterfaceId,
    ComponentId,
    TypeParamId,
    RangedId,
    BindId,
    FormNameId,
);
