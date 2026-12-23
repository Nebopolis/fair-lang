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
        let store = self.tree().store();
        let mut out = Printer::without_comments(store, self.tree().file());
        match write_slot_surface(store, slot, exported, &mut out) {
            SlotOutcome::Hidden => Some(DeclSurface::Hidden),
            SlotOutcome::Unhandled => None,
            SlotOutcome::Shown => {
                let text = out.finish(&[]).ok()?;
                let trimmed = text.trim();
                (!trimmed.is_empty()).then(|| DeclSurface::Shown(trimmed.to_owned()))
            }
        }
    }

    /// Source spans of type references in the public surface of `slot`.
    #[must_use]
    pub fn surface_type_spans(&self, slot: Slot, exported: bool) -> Vec<Span> {
        let mut spans = Vec::new();
        collect_surface_type_spans(self, slot, exported, &mut spans);
        spans
    }
}

fn push_expr_span(file: &File, expr: Id<Expr>, out: &mut Vec<Span>) {
    if let Some(span) = file.handles().span(Slot::from(expr)) {
        out.push(span);
    }
}

fn push_path_spans(file: &File, path: &Path, out: &mut Vec<Span>) {
    if let Some(span) = file.handles().span(Slot::from(path.head)) {
        out.push(span);
    }
    for &member in &path.rest {
        if let Some(span) = file.handles().span(Slot::from(member)) {
            out.push(span);
        }
    }
}

fn collect_slots_spans(file: &File, slots: &Slots, only_pub: bool, out: &mut Vec<Span>) {
    for noted in &slots.slots {
        match &noted.is.0 {
            SlotLine::Field(field) if !only_pub || field.vis.is_some() => {
                push_expr_span(file, field.ty, out);
            }
            SlotLine::Spread(spread) if !only_pub => push_expr_span(file, spread.0, out),
            SlotLine::Field(_) | SlotLine::Spread(_) => {}
        }
    }
}

fn collect_variant_spans(file: &File, variant: &VariantDecl, out: &mut Vec<Span>) {
    if let Some(slots) = &variant.fields {
        collect_slots_spans(file, slots, false, out);
    }
}

fn collect_sig_spans(file: &File, sig: &Signature, out: &mut Vec<Span>) {
    if let Some(params) = &sig.params {
        for param in params.iter() {
            push_expr_span(file, param.ty, out);
        }
    }
    if let Some(ret) = sig.result {
        push_expr_span(file, ret, out);
    }
}

fn collect_method_spans(file: &File, id: Id<MethodDecl>, exported: bool, out: &mut Vec<Span>) {
    if !exported {
        return;
    }
    let decl = file.tree().store().get(id);
    let head = match &decl.head.0 {
        Forks::Line(head, _) | Forks::Under(head, _) => head,
        Forks::Failed(_, _) => return,
    };
    for param in &head.params {
        if let Some(ty) = param.ty {
            push_expr_span(file, ty, out);
        }
    }
    if let Some(ret) = head.result {
        push_expr_span(file, ret, out);
    }
}

fn collect_provides_spans(file: &File, id: Id<ProvidesDecl>, out: &mut Vec<Span>) {
    if let Ok(head) = &file.tree().store().get(id).head {
        push_expr_span(file, head.of, out);
    }
}

fn collect_op_spans(file: &File, id: Id<OpDecl>, out: &mut Vec<Span>) {
    let Ok(head) = &file.tree().store().get(id).head else {
        return;
    };
    for input in &head.inputs {
        push_expr_span(file, input.ty, out);
    }
    if let Some(result) = &head.result {
        match &result.gives.0 {
            Gives::Typed(typed) => {
                push_expr_span(file, typed.ty, out);
                for variant in &typed.variants {
                    collect_variant_spans(file, variant, out);
                }
            }
            Gives::Variants(variants) => {
                for variant in variants.iter() {
                    collect_variant_spans(file, variant, out);
                }
            }
        }
    }
}

fn collect_type_children_spans(file: &File, under: &[Line<TypeChild>], out: &mut Vec<Span>) {
    for line in under {
        let Ok(child) = line.is() else {
            continue;
        };
        match &child.0 {
            TypeLine::Provides(id) => collect_provides_spans(file, *id, out),
            TypeLine::Method(marked) => {
                collect_method_spans(file, marked.decl, marked.exported(), out);
            }
            TypeLine::Part(_) => {}
        }
    }
}

fn collect_surface_type_spans(file: &File, slot: Slot, exported: bool, out: &mut Vec<Span>) {
    let store = file.tree().store();
    if let Some(id) = slot.of::<RecordDecl>() {
        let decl = store.get(id);
        if let Ok(head) = &decl.head {
            collect_slots_spans(file, &head.slots, head.opaque.is_some(), out);
        }
        collect_type_children_spans(file, &decl.under, out);
    } else if let Some(id) = slot.of::<EnumDecl>() {
        let decl = store.get(id);
        for variant in decl.variants() {
            collect_variant_spans(file, variant, out);
        }
        for line in &decl.under {
            let Ok(child) = line.is() else {
                continue;
            };
            match &child.0 {
                EnumLine::Provides(pid) => collect_provides_spans(file, *pid, out),
                EnumLine::Method(marked) => {
                    collect_method_spans(file, marked.decl, marked.exported(), out);
                }
                EnumLine::Subset(_) | EnumLine::Part(_) => {}
            }
        }
    } else if let Some(id) = slot.of::<AliasDecl>() {
        let decl = store.get(id);
        if let Ok(head) = &decl.head
            && let Some(of) = &head.of
        {
            push_expr_span(file, of.ty, out);
        }
        collect_type_children_spans(file, &decl.under, out);
    } else if let Some(id) = slot.of::<FnDecl>() {
        if exported && let Forks::Line(sig, _) | Forks::Under(sig, _) = &store.get(id).head.0 {
            collect_sig_spans(file, sig, out);
        }
    } else if let Some(id) = slot.of::<MethodDecl>() {
        collect_method_spans(file, id, exported, out);
    } else if let Some(id) = slot.of::<ProvidesDecl>() {
        collect_provides_spans(file, id, out);
    } else if let Some(id) = slot.of::<InterfaceDecl>() {
        for line in &store.get(id).under {
            let Ok(child) = line.is() else {
                continue;
            };
            match &child.0 {
                InterfaceLine::Op(op_id) => collect_op_spans(file, *op_id, out),
                InterfaceLine::Include(inc) => push_expr_span(file, inc.0, out),
                InterfaceLine::Part(_) => {}
            }
        }
    } else if let Some(id) = slot.of::<EffectDecl>() {
        if let Ok(head) = &store.get(id).head {
            collect_sig_spans(file, &head.sig, out);
        }
    } else if let Some(id) = slot.of::<MachineDecl>() {
        if let Ok(head) = &store.get(id).head {
            if let Some(owner) = &head.owner {
                push_path_spans(file, owner, out);
            }
            if let Some(refines) = &head.refines {
                push_path_spans(file, refines, out);
            }
            push_path_spans(file, &head.over, out);
            if let Some(on) = head.on {
                push_expr_span(file, on, out);
            }
        }
    } else if let Some(id) = slot.of::<ConstDecl>()
        && let Ok(head) = &store.get(id).head
    {
        push_expr_span(file, head.ty, out);
    } else if let Some(id) = slot.of::<VarDecl>()
        && let Ok(head) = &store.get(id).head
    {
        push_expr_span(file, head.ty, out);
    }
}

fn put_pub(exported: bool, out: &mut Printer<'_, Store>) {
    if exported {
        Pub::any().write(&Pub::Pub, out);
    }
}

fn write_slot_surface(
    store: &Store,
    slot: Slot,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    if let Some(id) = slot.of::<RecordDecl>() {
        return write_record_surface(store, id, exported, out);
    }
    if let Some(id) = slot.of::<EnumDecl>() {
        return write_enum_surface(store, id, exported, out);
    }
    if let Some(id) = slot.of::<AliasDecl>() {
        return write_alias_surface(store, id, exported, out);
    }
    if let Some(id) = slot.of::<FnDecl>() {
        return write_fn_surface(store, id, exported, out);
    }
    if let Some(id) = slot.of::<MethodDecl>() {
        return write_method_surface(store, id, exported, out);
    }
    if let Some(id) = slot.of::<ProvidesDecl>() {
        return write_provides_surface(store, id, out);
    }
    if slot.of::<AnswerDecl>().is_some() {
        return SlotOutcome::Hidden;
    }
    if let Some(id) = slot.of::<EffectDecl>() {
        return write_effect_surface(store, id, exported, out);
    }
    write_verbatim_slot(slot, exported, out)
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
    let decl = store.get(id);
    let Ok(head) = &decl.head else {
        return SlotOutcome::Unhandled;
    };
    let surface_head = if head.opaque.is_some() {
        opaque_surface_head(head)
    } else {
        head.clone()
    };
    out.open_line();
    put_pub(exported, out);
    record_head_shape().write(&surface_head, out);
    write_type_children(store, &decl.under, out);
    SlotOutcome::Shown
}

fn opaque_surface_head(head: &RecordHead) -> RecordHead {
    let mut kept = Vec::new();
    let mut dropped_any = false;
    for noted in &head.slots.slots {
        match &noted.is.0 {
            SlotLine::Field(field) if field.vis.is_some() => kept.push(Noted {
                before: Vec::new(),
                is: RecordSlot(SlotLine::Field(field.clone())),
                comment: None,
            }),
            SlotLine::Field(_) | SlotLine::Spread(_) => dropped_any = true,
        }
    }
    let etc = if dropped_any {
        Some(Etc::Etc)
    } else {
        head.slots.etc
    };
    RecordHead {
        opaque: head.opaque,
        name: head.name,
        params: head.params.clone(),
        slots: Slots { slots: kept, etc },
        invariant: None,
    }
}

fn write_enum_surface(
    store: &Store,
    id: Id<EnumDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    let decl = store.get(id);
    if !matches!(decl.head, crate::tree::Listing::Items(_, _)) {
        return SlotOutcome::Unhandled;
    }
    let header_only = ListOver {
        head: decl.head.clone(),
        under: Vec::new(),
    };
    out.open_line();
    put_pub(exported, out);
    enum_decl_shape().write(&header_only, out);
    write_enum_children(store, &decl.under, out);
    SlotOutcome::Shown
}

fn write_alias_surface(
    store: &Store,
    id: Id<AliasDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    let decl = store.get(id);
    let Ok(head) = &decl.head else {
        return SlotOutcome::Unhandled;
    };
    out.open_line();
    put_pub(exported, out);
    alias_head_shape().write(head, out);
    write_type_children(store, &decl.under, out);
    SlotOutcome::Shown
}

fn write_fn_surface(
    store: &Store,
    id: Id<FnDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    if !exported {
        return SlotOutcome::Hidden;
    }
    let decl = store.get(id);
    let sig = match &decl.head.0 {
        Forks::Line(sig, _) | Forks::Under(sig, _) => sig,
        Forks::Failed(_, _) => return SlotOutcome::Unhandled,
    };
    out.open_line();
    put_pub(true, out);
    fn_head_shape().write(sig, out);
    write_body_parts(&decl.under, out);
    SlotOutcome::Shown
}

fn write_effect_surface(
    store: &Store,
    id: Id<EffectDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    let decl = store.get(id);
    let Ok(head) = &decl.head else {
        return SlotOutcome::Unhandled;
    };
    out.open_line();
    put_pub(exported, out);
    effect_head_shape().write(head, out);
    write_body_parts(&decl.under, out);
    SlotOutcome::Shown
}

fn write_method_surface(
    store: &Store,
    id: Id<MethodDecl>,
    exported: bool,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    if !exported {
        return SlotOutcome::Hidden;
    }
    let decl = store.get(id);
    let (head, written_heads) = match &decl.head.0 {
        Forks::Line(head, bound) => {
            let mut heads = Vec::new();
            if let Some(MethodBoundIs::Frame(frame)) = bound.as_ref().map(|b| &b.0)
                && let Some(writes) = frame.writes()
            {
                for path in writes.iter() {
                    let name = store.get(path.head).as_str();
                    if !heads.contains(&name) {
                        heads.push(name);
                    }
                }
            }
            (head, heads)
        }
        Forks::Under(head, _) => (head, Vec::new()),
        Forks::Failed(_, _) => return SlotOutcome::Unhandled,
    };
    out.open_line();
    put_pub(true, out);
    method_head_shape().write(head, out);
    if !written_heads.is_empty() {
        word(Kw::Writes).write(&(), out);
        for (idx, name) in written_heads.iter().enumerate() {
            if idx > 0 {
                comma().write(&(), out);
            }
            out.put(TokClass::open(OpenClass::NAME), name);
        }
    }
    write_body_parts(&decl.under, out);
    SlotOutcome::Shown
}

fn write_provides_surface(
    store: &Store,
    id: Id<ProvidesDecl>,
    out: &mut Printer<'_, Store>,
) -> SlotOutcome {
    let decl = store.get(id);
    let Ok(head) = &decl.head else {
        return SlotOutcome::Unhandled;
    };
    out.open_line();
    provides_head_shape().write(head, out);
    let parts: Vec<&PartLine> = decl
        .under
        .iter()
        .filter_map(|line| match line.is().ok()? {
            ProvidesChild(ProvidesLine::Part(part_line)) => Some(part_line),
            ProvidesChild(ProvidesLine::Answer(_)) => None,
        })
        .collect();
    if !parts.is_empty() {
        out.indented(|out| {
            let shape = part();
            for part_line in parts {
                out.open_line();
                shape.write(part_line, out);
            }
        });
    }
    SlotOutcome::Shown
}

fn write_type_children(store: &Store, under: &[Line<TypeChild>], out: &mut Printer<'_, Store>) {
    let children: Vec<&TypeLine> = under
        .iter()
        .filter_map(|line| {
            let child = &line.is().ok()?.0;
            match child {
                TypeLine::Method(marked) if !marked.exported() => None,
                TypeLine::Part(_) | TypeLine::Provides(_) | TypeLine::Method(_) => Some(child),
            }
        })
        .collect();
    if children.is_empty() {
        return;
    }
    out.indented(|out| {
        let part_shape = part();
        for child in children {
            match child {
                TypeLine::Part(part_line) => {
                    out.open_line();
                    part_shape.write(part_line, out);
                }
                TypeLine::Provides(prov_id) => {
                    let _ = write_provides_surface(store, *prov_id, out);
                }
                TypeLine::Method(marked) => {
                    let _ = write_method_surface(store, marked.decl, true, out);
                }
            }
        }
    });
}

fn write_enum_children(store: &Store, under: &[Line<EnumChild>], out: &mut Printer<'_, Store>) {
    let children: Vec<&EnumLine> = under
        .iter()
        .filter_map(|line| {
            let child = &line.is().ok()?.0;
            match child {
                EnumLine::Method(marked) if !marked.exported() => None,
                EnumLine::Subset(_)
                | EnumLine::Provides(_)
                | EnumLine::Method(_)
                | EnumLine::Part(_) => Some(child),
            }
        })
        .collect();
    if children.is_empty() {
        return;
    }
    out.indented(|out| {
        let part_shape = part();
        let subset_shape = SubsetRule::shape();
        for child in children {
            match child {
                EnumLine::Subset(id) => {
                    out.open_line();
                    subset_shape.write(id, out);
                }
                EnumLine::Part(part_line) => {
                    out.open_line();
                    part_shape.write(part_line, out);
                }
                EnumLine::Provides(prov_id) => {
                    let _ = write_provides_surface(store, *prov_id, out);
                }
                EnumLine::Method(marked) => {
                    let _ = write_method_surface(store, marked.decl, true, out);
                }
            }
        }
    });
}

fn write_body_parts(under: &[Line<BodyLine>], out: &mut Printer<'_, Store>) {
    let parts: Vec<&PartLine> = under
        .iter()
        .filter_map(|line| match line.is().ok()? {
            BodyLine(Stated::Part(part_line)) => Some(part_line),
            BodyLine(Stated::Rule(_)) => None,
        })
        .collect();
    if parts.is_empty() {
        return;
    }
    out.indented(|out| {
        let shape = part();
        for part_line in parts {
            out.open_line();
            shape.write(part_line, out);
        }
    });
}

#[cfg(test)]
mod tests {
    use fair_lang_base::FileId;

    use super::DeclSurface;
    use crate::file::Language;
    use crate::forms::{FnDecl, MethodDecl, OpDecl, ProvidesDecl, RecordDecl, Transition};
    use crate::store::Slot;

    fn shown(surface: Option<DeclSurface>) -> String {
        match surface {
            Some(DeclSurface::Shown(text)) => text,
            other => panic!("expected DeclSurface::Shown, got {other:?}"),
        }
    }

    fn parse(src: &str) -> crate::file::File {
        let lang = Language::new();
        let file = lang.read(FileId::of_design(0), src);
        let _ = lang
            .write(&file)
            .unwrap_or_else(|e| panic!("parse errors for:\n{src}\n{e:?}"));
        file
    }

    #[test]
    fn opaque_record_strips_private_fields_comments_where_provides_bodies_and_private_ops() {
        let src = "\
# fair 1.0
pub opaque record Store {
  # internal \"raw\" field { with comma, brace }
  secret_entries: set[int],
  # visible field comment
  pub label: text
} where secret_entries ≠ {}
  via cost.table
  provides Named
    op label = this.secret_entries
  pub op lookup(
    self,
    id: int
  ) → int = helper(self.secret_entries, id)
    via cost.budget { all = true }
  op private_compact(self) → bool = true
    via cost.budget { all = true }
  pub op mutate(self, x: int) → bool writes self.secret_entries
    rule r_mut must then self.secret_entries' ≠ {}
";
        let file = parse(src);
        let rec_slot = file
            .tree()
            .store()
            .each::<RecordDecl>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("record slot");
        let rendered = shown(file.surface(rec_slot, true));

        assert!(
            rendered.contains("pub opaque record Store { pub label: text, etc }"),
            "{rendered}"
        );
        assert!(rendered.contains("via cost.table"), "{rendered}");
        assert!(rendered.contains("provides Named"), "{rendered}");
        assert!(
            rendered.contains("pub op lookup(self, id: int) → int"),
            "{rendered}"
        );
        assert!(
            rendered.contains("via cost.budget { all = true }"),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub op mutate(self, x: int) → bool writes self"),
            "{rendered}"
        );

        assert!(
            !rendered.contains("secret_entries"),
            "private field leaked:\n{rendered}"
        );
        assert!(
            !rendered.contains("private_compact"),
            "private op leaked:\n{rendered}"
        );
        assert!(!rendered.contains("helper("), "op body leaked:\n{rendered}");
        assert!(
            !rendered.contains("r_mut"),
            "internal op rule leaked:\n{rendered}"
        );
        assert!(!rendered.contains('#'), "comment leaked:\n{rendered}");
        // Private op's `via cost.budget` must NOT attach to the previous pub op (`lookup` has only one).
        assert_eq!(
            rendered.matches("via cost.budget").count(),
            1,
            "private op attribute leaked onto previous pub op:\n{rendered}"
        );
    }

    #[test]
    fn enum_and_standalone_slots_strip_pattern_bodies_and_private_decls() {
        let src = "\
# fair 1.0
pub enum Mode = fast | slow { delay: int }
  pub op tag(self) → text
    | Mode.fast → \"fast\"
    | Mode.slow { etc } → \"slow\"
  op hidden_rank(self) → int = 1
    via cost.uses { n = 1 }
pub fn compute(x: int) → int = (
  x + 1
)
  via cost.budget { all = true }
fn internal_helper(x: int) → int = x
";
        let file = parse(src);
        let enum_slot = file
            .tree()
            .store()
            .each::<crate::forms::EnumDecl>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("enum");
        let enum_rendered = shown(file.surface(enum_slot, true));
        assert!(
            enum_rendered.contains("pub enum Mode = fast | slow { delay: int }"),
            "{enum_rendered}"
        );
        assert!(
            enum_rendered.contains("pub op tag(self) → text"),
            "{enum_rendered}"
        );
        assert!(!enum_rendered.contains("| Mode.fast"), "{enum_rendered}");
        assert!(!enum_rendered.contains("hidden_rank"), "{enum_rendered}");
        assert!(!enum_rendered.contains("cost.uses"), "{enum_rendered}");

        let fns: Vec<Slot> = file
            .tree()
            .store()
            .each::<FnDecl>()
            .map(|(id, _)| Slot::from(id))
            .collect();
        assert_eq!(fns.len(), 2);
        let pub_fn = shown(file.surface(fns[0], true));
        assert_eq!(
            pub_fn,
            "pub fn compute(x: int) → int\n  via cost.budget { all = true }"
        );
        assert_eq!(file.surface(fns[1], false), Some(DeclSurface::Hidden));

        let methods: Vec<Slot> = file
            .tree()
            .store()
            .each::<MethodDecl>()
            .map(|(id, _)| Slot::from(id))
            .collect();
        assert_eq!(methods.len(), 2);
        assert_eq!(
            file.surface(methods[0], true),
            Some(DeclSurface::Shown("pub op tag(self) → text".to_owned()))
        );
        assert_eq!(file.surface(methods[1], false), Some(DeclSurface::Hidden));

        // Standalone provides renders header only.
        let prov_src =
            "# fair 1.0\npub record R { a: int }\n  provides Named\n    op label = \"x\"\n";
        let prov_file = parse(prov_src);
        let prov_slot = prov_file
            .tree()
            .store()
            .each::<ProvidesDecl>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("provides slot");
        assert_eq!(
            prov_file.surface(prov_slot, false),
            Some(DeclSurface::Shown("provides Named".to_owned()))
        );
    }

    #[test]
    fn zero_pub_opaque_multiline_bodies_and_surface_type_spans() {
        let src = "\
# fair 1.0
record HiddenModel { raw: int }
record Config { limit: int }
enum Phase = idle | done
record MachineState { phase: Phase }
enum Event = start
pub opaque record AllPrivate {
  # private \"model\" { , }
  hidden: HiddenModel
} where hidden.raw ≥ 0
  pub op build(
    self,
    cfg: Config
  ) → AllPrivate = _ {
    hidden = HiddenModel { raw = cfg.limit }
  }
  op private_only(self, h: HiddenModel) → int = (
    h.raw
  )
pub fn make_default(cfg: Config) → AllPrivate = (
  AllPrivate { hidden = HiddenModel { raw = cfg.limit } }
)
machine lifecycle over MachineState.phase on Event initial idle terminal done otherwise refuse
  idle on start → done
";
        let file = parse(src);
        let records: Vec<Slot> = file
            .tree()
            .store()
            .each::<RecordDecl>()
            .map(|(id, _)| Slot::from(id))
            .collect();
        assert_eq!(records.len(), 4);
        let all_priv_slot = records[3];
        let rendered = shown(file.surface(all_priv_slot, true));
        assert!(
            rendered.contains("pub opaque record AllPrivate { etc }"),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub op build(self, cfg: Config) → AllPrivate"),
            "{rendered}"
        );
        assert!(!rendered.contains("HiddenModel"), "{rendered}");
        assert!(!rendered.contains("private_only"), "{rendered}");
        assert!(!rendered.contains("hidden"), "{rendered}");

        // Surface type spans on AllPrivate must cover `Config` (in `pub op build`), NOT
        // `HiddenModel` (in private field / `= _ {` body / private op).
        let spans = file.surface_type_spans(all_priv_slot, true);
        let texts: Vec<&str> = spans
            .iter()
            .map(|s| &src[s.start() as usize..s.end() as usize])
            .collect();
        assert!(
            texts.contains(&"Config"),
            "expected Config in surface type spans: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("HiddenModel")),
            "private model type leaked into surface spans: {texts:?}"
        );

        // Trailing `=` with body on next line strips cleanly.
        let fn_slot = file
            .tree()
            .store()
            .each::<FnDecl>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("fn slot");
        assert_eq!(
            file.surface(fn_slot, true),
            Some(DeclSurface::Shown(
                "pub fn make_default(cfg: Config) → AllPrivate".to_owned()
            ))
        );

        // Machine surface type spans cover both `MachineState` (record) and `Event`.
        let mach_slot = file
            .tree()
            .store()
            .each::<crate::forms::MachineDecl>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("machine slot");
        let mach_texts: Vec<&str> = file
            .surface_type_spans(mach_slot, false)
            .iter()
            .map(|s| &src[s.start() as usize..s.end() as usize])
            .collect();
        assert!(
            mach_texts.contains(&"MachineState") && mach_texts.contains(&"Event"),
            "expected MachineState and Event in machine spans: {mach_texts:?}"
        );

        // Standalone transition slot renders cleanly instead of returning None.
        let trans_slot = file
            .tree()
            .store()
            .each::<Transition>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("transition slot");
        assert_eq!(
            file.surface(trans_slot, false),
            Some(DeclSurface::Shown("idle on start → done".to_owned()))
        );
    }

    #[test]
    fn non_self_writes_interface_op_and_transparent_record_comments() {
        let src = "\
# fair 1.0
var audit_log: int
pub record Transparent {
  # field comment
  id: int,
  tag: text # inline comment
}
pub interface Runner
  # op comment
  op run(x: int) → bool
pub opaque record Store { secret: int }
  pub op log_only(self) → bool writes audit_log
  pub op log_and_self(self) → bool writes self.secret, audit_log
";
        let file = parse(src);
        let records: Vec<Slot> = file
            .tree()
            .store()
            .each::<RecordDecl>()
            .map(|(id, _)| Slot::from(id))
            .collect();
        assert_eq!(
            shown(file.surface(records[0], true)),
            "pub record Transparent { id: int, tag: text }"
        );
        let store_surface = shown(file.surface(records[1], true));
        assert!(
            store_surface.contains("pub op log_only(self) → bool writes audit_log"),
            "non-self writes must not turn into `writes self`:\n{store_surface}"
        );
        assert!(
            store_surface.contains("pub op log_and_self(self) → bool writes self, audit_log"),
            "mixed writes must collapse self field and keep non-self head:\n{store_surface}"
        );
        assert!(!store_surface.contains("secret"), "{store_surface}");

        let op_slot = file
            .tree()
            .store()
            .each::<OpDecl>()
            .map(|(id, _)| Slot::from(id))
            .next()
            .expect("interface op slot");
        assert_eq!(
            file.surface(op_slot, false),
            Some(DeclSurface::Shown("op run(x: int) → bool".to_owned()))
        );
    }
}
