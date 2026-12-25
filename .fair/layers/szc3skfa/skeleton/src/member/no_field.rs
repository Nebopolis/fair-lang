//! Why a member read by name reads no field, sealed.

use fair_base::{Cited, CitedText};
use fair_lang_base::{Reported, Span, error_code};

use crate::codes::TypesCode;
use crate::kind::TyId;
use fair_names::scope::missing::Miss;
use fair_names::symbols::{Group, Sym, VariantId};

/// Why a member read by name of a value of a type reads no field.
#[derive(Clone, Debug)]
pub struct NoField<V>(pub(crate) NoFieldKind<V>);

#[derive(Clone, Debug)]
pub(crate) enum NoFieldKind<V> {
    /// The type is an error, or the fields of a record it is are not all
    /// known: the error says why.
    Broken(Reported),
    /// The value is of the one record or variant, which has no field by the
    /// name.
    NoMember(Sym),
    /// These arms of the type have no field by the name.
    Lacking(Vec<TyId<V>>),
    /// The field is of the first type in one arm and of the second in
    /// another, and no one type is both.
    Apart(TyId<V>, TyId<V>),
    /// The value may be none.
    Optional,
    /// The value names a node of this kind of node, which has no fields.
    NodeKind(VariantId),
    /// The type has no fields.
    NoFields,
    /// The type is an interface, which has no fields: its value is read by
    /// its ops.
    Interface,
    /// The type is a variable the body does not solve.
    Unsolved,
}

impl<V> NoField<V> {
    /// Whether what the value is of has no field by the name, though it
    /// has fields.
    #[must_use]
    pub const fn no_member(&self) -> bool {
        todo!()
    }

    /// Why the member `written`, asked by its name, read at `at` of a value
    /// of the type `whole` names nothing, with each type as `say` says it.
    pub fn miss_by_name(
        self,
        whole: TyId<V>,
        written: &CitedText<Cited>,
        at: Span,
        say: &mut dyn FnMut(TyId<V>) -> CitedText<Cited>,
    ) -> Miss {
        todo!()
    }

    /// Why the field its line resolved, cited or spelled as `written`, read at
    /// `at` of a value of the type `whole`, cannot be read, with each type as
    /// `say` says it: such a field is read by no name, so a record or arms
    /// without it have no such field. A read by name words the rest so too.
    pub fn miss_of_field(
        self,
        whole: TyId<V>,
        written: &CitedText<Cited>,
        at: Span,
        say: &mut dyn FnMut(TyId<V>) -> CitedText<Cited>,
    ) -> Miss {
        todo!()
    }
}
