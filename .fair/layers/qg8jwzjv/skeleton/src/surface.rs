//! AST-driven public-surface rendering of `.fair` declarations for skeleton views.

use fair_lang_base::{Id, Span};

use crate::climb::Tokens as _;
use crate::expression::{Expr, comma, word};
use crate::file::File;
use crate::forms::{
    AliasDecl, AnswerDecl, BodyLine, ComponentDecl, ComponentRule, ConstDecl, ConstRule,
    EffectDecl, EnumChild, EnumDecl, EnumLine, FlowDecl, FlowRule, FnDecl, Gives, InterfaceDecl,
    InterfaceLine, InterfaceRule, MachineDecl, MachineRule, MethodBoundIs, MethodDecl, OpDecl,
    OpRule, PartLine, ProvidesChild, ProvidesDecl, ProvidesLine, Pub, RecordDecl, RecordHead,
    RecordSlot, RuleDecl, RuleRule, SectionDecl, SectionRule, Signature, SlotLine, Slots, Stated,
    SubsetDecl, SubsetRule, Transition, TransitionRule, TypeChild, TypeLine, UnitDecl, UnitRule,
    ValueDecl, ValueLineRule, VarDecl, VarRule, VariantDecl, alias_head_shape, effect_head_shape,
    enum_decl_shape, fn_head_shape, method_head_shape, part, provides_head_shape,
    record_head_shape,
};
use crate::member::Path;
use crate::pattern::Etc;
use crate::print::Printer;
use crate::shape::{Entry as _, Write};
use crate::store::{Slot, Store};
use crate::token::{OpenClass, TokClass};
use crate::tree::{Forks, Line, ListOver, Noted};
use crate::word::Kw;

/// Public-surface outcome for a declaration slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclSurface {
    /// Rendered surface text with comments, opaque model fields, and bodies stripped.
    Shown(String),
    /// Deliberately omitted private helper (`fn`, private `op`, or `provides` op answer).
    Hidden,
}

enum SlotOutcome {
    Shown,
    Hidden,
    Unhandled,
}

impl File {
    /// Renders the public surface of `slot`, or returns [`DeclSurface::Hidden`] for private helpers.
    #[must_use]
    pub fn surface(&self, slot: Slot, exported: bool) -> Option<DeclSurface> {
        todo!()
    }

    /// Source spans of type references in the public surface of `slot`.
    #[must_use]
    pub fn surface_type_spans(&self, slot: Slot, exported: bool) -> Vec<Span> {
        todo!()
    }
}

fn push_expr_span(file: &File, expr: Id<Expr>, out: &mut Vec<Span>) {
    todo!()
}

fn push_path_spans(file: &File, path: &Path, out: &mut Vec<Span>) {
    todo!()
}

fn collect_slots_spans(file: &File, slots: &Slots, only_pub: bool, out: &mut Vec<Span>) {
    todo!()
}

fn collect_variant_spans(file: &File, variant: &VariantDecl, out: &mut Vec<Span>) {
    todo!()
}

fn collect_sig_spans(file: &File, sig: &Signature, out: &mut Vec<Span>) {
    todo!()
}

fn collect_method_spans(file: &File, id: Id<MethodDecl>, exported: bool, out: &mut Vec<Span>) {
    todo!()
}

fn collect_provides_spans(file: &File, id: Id<ProvidesDecl>, out: &mut Vec<Span>) {
    todo!()
}

fn collect_op_spans(file: &File, id: Id<OpDecl>, out: &mut Vec<Span>) {
    todo!()
}

fn collect_type_children_spans(file: &File, under: &[Line<TypeChild>], out: &mut Vec<Span>) {
    todo!()
}

fn collect_surface_type_spans(file: &File, slot: Slot, exported: bool, out: &mut Vec<Span>) {
    todo!()
}

fn put_pub(exported: bool, out: &mut Printer<'_, Store>) {
    todo!()
}

fn write_slot_surface(
    store: &Store,
    slot: Slot,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_verbatim_slot(slot: Slot, exported: bool, out: &mut Printer<'_, Store>) -> SlotOutcome {
    macro_rules! verbatim {
        ($decl:ty, $rule:ty) => {
            if let Some(id) = slot.of::<$decl>() {
                out.open_line();
                put_pub(exported, out);
                <$rule>::shape().write(&id, out);
                return SlotOutcome::Shown;
            }
        };
    }
    verbatim!(ConstDecl, ConstRule);
    verbatim!(InterfaceDecl, InterfaceRule);
    verbatim!(OpDecl, OpRule);
    verbatim!(MachineDecl, MachineRule);
    verbatim!(Transition, TransitionRule);
    verbatim!(RuleDecl, RuleRule);
    verbatim!(UnitDecl, UnitRule);
    verbatim!(VarDecl, VarRule);
    verbatim!(SubsetDecl, SubsetRule);
    verbatim!(ComponentDecl, ComponentRule);
    verbatim!(FlowDecl, FlowRule);
    verbatim!(SectionDecl, SectionRule);
    verbatim!(ValueDecl, ValueLineRule);
    SlotOutcome::Unhandled
}

fn write_record_surface(
    store: &Store,
    id: Id<RecordDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn opaque_surface_head(head: &RecordHead) -> RecordHead {
    todo!()
}

fn write_enum_surface(
    store: &Store,
    id: Id<EnumDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_alias_surface(
    store: &Store,
    id: Id<AliasDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_fn_surface(
    store: &Store,
    id: Id<FnDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_effect_surface(
    store: &Store,
    id: Id<EffectDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_method_surface(
    store: &Store,
    id: Id<MethodDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_provides_surface(
    store: &Store,
    id: Id<ProvidesDecl>,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    todo!()
}

fn write_type_children(store: &Store, under: &[Line<TypeChild>], out: &mut Printer<'_, Store>) {
    todo!()
}

fn write_enum_children(store: &Store, under: &[Line<EnumChild>], out: &mut Printer<'_, Store>) {
    todo!()
}

fn write_body_parts(under: &[Line<BodyLine>], out: &mut Printer<'_, Store>) {
    todo!()
}

#[cfg(test)]
mod tests {
    use fair_lang_base::FileId;

    use super::DeclSurface;
    use crate::file::Language;
    use crate::forms::{FnDecl, MethodDecl, OpDecl, ProvidesDecl, RecordDecl, Transition};
    use crate::store::Slot;

    fn shown(surface: Option<DeclSurface>) -> String {
        todo!()
    }

    fn parse(src: &str) -> crate::file::File {
        todo!()
    }

    #[test]
    fn opaque_record_strips_private_fields_comments_where_provides_bodies_and_private_ops() {
        todo!()
    }

    #[test]
    fn enum_and_standalone_slots_strip_pattern_bodies_and_private_decls() {
        todo!()
    }

    #[test]
    fn zero_pub_opaque_multiline_bodies_and_surface_type_spans() {
        todo!()
    }

    #[test]
    fn non_self_writes_interface_op_and_transparent_record_comments() {
        todo!()
    }
}
