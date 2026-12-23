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
        match &self.0 {
            NoFieldKind::NoMember(_) | NoFieldKind::Lacking(_) => true,
            NoFieldKind::Broken(_)
            | NoFieldKind::Apart(..)
            | NoFieldKind::Optional
            | NoFieldKind::NodeKind(_)
            | NoFieldKind::NoFields
            | NoFieldKind::Interface
            | NoFieldKind::Unsolved => false,
        }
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
        match self.0 {
            NoFieldKind::NoMember(of) => Miss::NoMember { of },
            NoFieldKind::Lacking(lacking) => {
                let whole = say(whole);
                let mut what = CitedText::new()
                    .then(written)
                    .text(" is read of a ")
                    .then(&whole)
                    .text(", and ");
                for (at, ty) in lacking.into_iter().enumerate() {
                    if at > 0 {
                        what = what.text(", ");
                    }
                    what = what.then(&say(ty));
                }
                what = what.text(
                    " has no such field: read it where a condition says which it is, as under \
                     `x is …`",
                );
                Miss::Broken(Reported::new(
                    error_code!(TypesCode::Field),
                    at,
                    what.into(),
                ))
            }
            other => NoField(other).miss_of_field(whole, written, at, say),
        }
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
        let (code, what) = match self.0 {
            NoFieldKind::Broken(why) => return Miss::Broken(why),
            NoFieldKind::NoMember(_) | NoFieldKind::Lacking(_) => {
                let what = CitedText::new()
                    .then(written)
                    .text(" is read of a ")
                    .then(&say(whole))
                    .text(", which has no such field");
                (error_code!(TypesCode::Field), what)
            }
            NoFieldKind::NodeKind(of) => return Miss::NoMembers { of: of.symbol() },
            NoFieldKind::Unsolved => {
                let what = CitedText::new()
                    .text("cannot tell the type of what ")
                    .then(written)
                    .text(" is read of, write it");
                (error_code!(TypesCode::Form), what)
            }
            NoFieldKind::Apart(one, other) => {
                let (one, other) = (say(one), say(other));
                let what = CitedText::new()
                    .then(written)
                    .text(" is a ")
                    .then(&one)
                    .text(" in one arm and a ")
                    .then(&other)
                    .text(" in another: read it where a condition says which arm the value is of");
                (error_code!(TypesCode::Field), what)
            }
            NoFieldKind::Optional => {
                let what = CitedText::new()
                    .then(written)
                    .text(" is read of a ")
                    .then(&say(whole))
                    .text(
                        ", which may be none: read it where a condition says it is not, as in \
                         `x ≠ none ∧ x.",
                    )
                    .text(fair_base::Plainly(written).to_string().trim_matches('`'))
                    .text(" …` or under `x is …`");
                (error_code!(TypesCode::Mismatch), what)
            }
            NoFieldKind::NoFields => {
                let what = CitedText::new()
                    .then(written)
                    .text(" is read of a ")
                    .then(&say(whole))
                    .text(", which has no fields");
                (error_code!(TypesCode::Field), what)
            }
            NoFieldKind::Interface => {
                let what = CitedText::new()
                    .then(written)
                    .text(" is read of a ")
                    .then(&say(whole))
                    .text(", an interface, which has no fields: call one of its ops, as `x.Op(v)`");
                (error_code!(TypesCode::Interface), what)
            }
        };
        Miss::Broken(Reported::new(code, at, what.into()))
    }
}
