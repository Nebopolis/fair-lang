//! Constructed values: a record or a variant built of its fields.

use std::collections::BTreeMap;

use fair_base::Name;
use fair_lang_base::{Reported, error_code};
use fair_names::codes::NamesCode;
use fair_names::layout::LaidOut;
use fair_names::path_at::PathAt;
use fair_names::scope::Named;
use fair_names::scope::missing::Miss;
use fair_names::symbols::{
    FieldId, FieldOwner, Group as _, Holder, RecordId, Sym, TypeParamId, VariantId,
};
use fair_syntax::{Expr, InStore, InlineParts, Item, ItemFold, Member, Node, NodeRef};
use fair_terms::{Arose, AskHow, Building, Constructed, FieldSource};
use fair_types::codes::TypesCode;
use fair_types::fit::Fit;
use fair_types::kind::{Base, Fills, HolesName, OpenTy, Ty};
use fair_types::read::Ctx;

use crate::elab::Elab;
use crate::expr::DraftTerm;

#[derive(Clone, Copy)]
struct GivenField {
    term: DraftTerm,
    punned: bool,
}

struct Filling<'f, 'e, 'a, 'x> {
    elab: &'f mut Elab<'e, 'a>,
    asked: &'x [FieldAsked],
    holder: Sym,
    /// True only for open placeholder records in `deliver` (unregistered deliverable kinds):
    /// unknown kind-specific fields are skipped without elaborating their values.
    skip_unknown: bool,
    written: BTreeMap<FieldId, GivenField>,
    spreads: Vec<Spread>,
    parts: Vec<DraftTerm>,
    faults: Vec<DraftTerm>,
    names: Vec<(NodeRef, Named)>,
}

impl<'e, 'a> Filling<'_, 'e, 'a, '_> {
    fn field(
        &mut self,
        node: NodeRef,
        name: &Name,
        punned: bool,
        read: impl FnOnce(&mut Elab<'e, 'a>, Option<OpenTy>) -> DraftTerm,
    ) {
        let found = self.asked.iter().find(|slot| slot.name == *name);
        let hint = found.map(|slot| slot.ty);
        let by = match found {
            Some(slot) => Arose::Field(slot.field),
            None => self.elab.draft.arose,
        };
        let term = self.elab.asked_by(by, |elab| read(elab, hint));
        self.parts.push(term);
        let Some(found) = found else {
            let (fault, missed) = self.elab.no_field(node, name, self.holder, vec![term]);
            self.faults.push(fault);
            if !punned {
                self.names.push((node, missed));
            }
            return;
        };
        if !punned {
            let named = Named::Names(found.field.symbol());
            self.names.push((node, named));
        }
        let elab = &mut *self.elab;
        let bare = elab.bare(term);
        if let Some(&sym) = elab.draft.name_terms.get(&bare) {
            elab.draft.members.push((found.field, sym));
        } else if let Some(&of) = elab.draft.type_terms.get(&bare) {
            // A type whose members a `member[…]` field names holds them.
            let holds =
                (self.asked.iter()).any(|slot| elab.asks_member(slot.ty) == Some(found.field));
            match elab.holder_of(of) {
                Some(holder) => elab.draft.members.push((found.field, holder)),
                None if holds => {
                    let what = fair_base::CitedText::new()
                        .cite(
                            elab.types
                                .tables()
                                .0
                                .names()
                                .symbols()
                                .path(found.field.symbol()),
                        )
                        .text(" names no record or enum, and another field names its members");
                    let why = Reported::new(
                        error_code!(TypesCode::Mismatch),
                        elab.types.tables().0.names().files().span(node),
                        what.into(),
                    );
                    let fault = elab.broken(why, node, Vec::new());
                    self.faults.push(fault);
                }
                None => {}
            }
        }
        let from = GivenField { term, punned };
        if self.written.insert(found.field, from).is_some() {
            let symbols = self.elab.types.tables().0.names().symbols();
            let what = fair_base::CitedText::new()
                .text("the field ")
                .cite(symbols.path(found.field.symbol()))
                .text(" is given twice");
            let fault = self
                .elab
                .fail(error_code!(TypesCode::Field), node, what, Vec::new());
            self.faults.push(fault);
        }
    }
    fn is_unknown_skipped(&self, name: &Name) -> bool {
        self.skip_unknown && self.asked.iter().all(|slot| slot.name != *name)
    }

    fn skip_span(&mut self, within: fair_lang_base::Span) {
        let names = self.elab.types.tables().0.names();
        let files = names.files();
        let skipped: Vec<NodeRef> = names
            .unsettled()
            .filter(|&at| {
                let span = files.span(at);
                span.file() == within.file()
                    && within.start() <= span.start()
                    && span.end() <= within.end()
            })
            .collect();
        for at in skipped {
            self.names.push((at, Named::Code));
        }
    }
}

impl<'p, 'e> ItemFold<'p> for Filling<'_, 'e, 'p, '_> {
    type Out = ();

    fn given(&mut self, member: Node<'p, Member>, value: Node<'p, Expr>) {
        if self.is_unknown_skipped(member.name()) {
            self.names.push((member.at(), Named::Code));
            let span = self.elab.types.tables().0.names().files().span(value.at());
            self.skip_span(span);
            return;
        }
        let read = |elab: &mut Elab<'e, 'p>, hint: Option<OpenTy>| match hint {
            Some(ty) => elab.check(value, ty),
            None => elab.infer(value, None),
        };
        self.field(member.at(), member.name(), false, read);
    }

    fn punned(&mut self, name: Node<'p, Name>) {
        if self.is_unknown_skipped(name.name()) {
            self.names.push((name.at(), Named::Code));
            return;
        }
        let node = name.at();
        let read = |elab: &mut Elab<'e, 'p>, hint: Option<OpenTy>| {
            let read = elab.path(node, &PathAt::named(name), hint);
            hint.map_or(read, |ty| elab.coerce(read, ty))
        };
        self.field(node, name.name(), true, read);
    }

    fn spread(&mut self, of: Node<'p, Expr>) {
        let value = self.elab.infer(of, None);
        self.parts.push(value);
        match self.elab.spread(value, self.asked, self.holder) {
            Ok(spread) => self.spreads.push(spread),
            Err(fault) => self.faults.push(fault),
        }
    }

    // fair-syntax refined or reported each `@f`, so none is a value here.
    fn bound(&mut self, _name: Node<'p, Name>) {}
}

pub(super) struct FieldAsked {
    pub(super) field: FieldId,
    name: Name,
    pub(super) ty: OpenTy,
}

struct Spread {
    value: DraftTerm,
    gives: Vec<FieldAsked>,
}

enum FieldSlot {
    Given(GivenField),
    Spread { spread: usize, field: FieldId },
    Open,
    Faulted,
}

struct ItemsGiven {
    slots: Vec<FieldSlot>,
    spreads: Vec<DraftTerm>,
    parts: Vec<DraftTerm>,
    faults: Vec<DraftTerm>,
    names: Vec<(NodeRef, Named)>,
}

impl<'a> Elab<'_, 'a> {
    pub(super) fn build(
        &mut self,
        at: NodeRef,
        head: Option<Node<'a, Expr>>,
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        match head {
            Some(of) => self.build_named(at, of, items, hint),
            None => self.build_asked(at, items, hint),
        }
    }

    pub(super) fn record_of(&mut self, ty: OpenTy) -> Option<(RecordId, Vec<OpenTy>)> {
        let ty = self.types.peel_refined(ty);
        let (of, args) = self.types.tables().1.ty(ty).laid_out_at()?;
        Some((of, args.to_vec()))
    }

    fn build_asked(
        &mut self,
        at: NodeRef,
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let Some(hint) = hint else {
            let what = "`_ { … }` builds the record asked where it stands, and no record is \
                        asked here: name the record";
            return self.fail(error_code!(TypesCode::Form), at, what, Vec::new());
        };
        let asked = self.peel(hint);
        let arms: Vec<OpenTy> = (self.types.tables().1.ty(asked).arms_of().into_iter())
            .map(Ty::id)
            .collect();
        let records: Vec<(RecordId, Vec<OpenTy>)> =
            arms.iter().filter_map(|arm| self.record_of(*arm)).collect();
        if let [(of, args)] = &records[..] {
            return self.build_record(at, (*of, args), items, None);
        }
        let said = self.types.said(hint);
        let interface = !self.types.tables().1.ty(asked).interfaces().is_empty();
        if records.is_empty() && interface {
            let what = fair_base::CitedText::new().text("a ").then(&said).text(
                " is asked here, an interface, which has no fields of its own: build a value \
                     of a type that provides it, by its name",
            );
            return self.fail(error_code!(TypesCode::Interface), at, what, Vec::new());
        }
        if records.is_empty() {
            let what = fair_base::CitedText::new()
                .text("a ")
                .then(&said)
                .text(" is asked here, which is no record: `_ { … }` builds a record");
            return self.fail(error_code!(TypesCode::Mismatch), at, what, Vec::new());
        }
        let mut fitting = Vec::new();
        for (of, args) in &records {
            let built = self.trial(|elab| {
                let term = elab.build_record(at, (*of, args), items.clone(), None);
                let holds = elab.cause(&[term]).is_none();
                let outcome = if holds {
                    fair_types::Trial::Keep
                } else {
                    fair_types::Trial::Discard
                };
                (holds.then_some(term), outcome)
            });
            fitting.extend(built.map(|term| (*of, term)));
        }
        let symbols = self.types.tables().0.names().symbols();
        let named = |of: &[RecordId]| -> fair_base::CitedText<fair_base::Cited> {
            let mut out = fair_base::CitedText::new();
            for (at, one) in of.iter().enumerate() {
                if at > 0 {
                    out = out.text(", ");
                }
                out = out.cite(symbols.path(one.symbol()));
            }
            out
        };
        match &fitting[..] {
            [(_, term)] => *term,
            [] => {
                let all: Vec<RecordId> = records.iter().map(|(of, _)| *of).collect();
                let what = fair_base::CitedText::new()
                    .text("no record of ")
                    .then(&said)
                    .text(" is built of these fields: it is one of ")
                    .then(&named(&all))
                    .text(", name the one meant to see what it lacks");
                self.fail(error_code!(TypesCode::Mismatch), at, what, Vec::new())
            }
            [..] => {
                let all: Vec<RecordId> = fitting.iter().map(|(of, _)| *of).collect();
                let what = fair_base::CitedText::new()
                    .text("more than one record of ")
                    .then(&said)
                    .text(" is built of these fields: ")
                    .then(&named(&all))
                    .text(", name the one meant");
                self.fail(error_code!(NamesCode::Ambiguous), at, what, Vec::new())
            }
        }
    }

    fn build_owner(
        &mut self,
        owner: FieldOwner,
        at: NodeRef,
        written: &[Node<'a, Expr>],
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        match owner {
            FieldOwner::Record(id) => {
                let args = self.record_args(id, written, hint);
                self.build_record(at, (id, &args), items, None)
            }
            FieldOwner::Variant(id) => self.build_variant(at, id, items, hint),
        }
    }

    fn build_named(
        &mut self,
        at: NodeRef,
        of: Node<'a, Expr>,
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let (head, written) = of.type_head();
        let written: Vec<Node<'a, Expr>> = written.collect();
        let Some(steps) = head.path() else {
            let base = self.infer(of, None);
            return self.build_update(at, base, items);
        };
        let path = PathAt::steps(steps);
        let here = head.at();
        let (names, reached) = self.resolve(here, &path, hint);
        let found = (reached.symbol())
            .and_then(|found| self.types.tables().0.names().layouts().named(found).ok());
        let Some(term) = found
            .and_then(FieldOwner::of)
            .map(|of| self.build_owner(of, at, &written, items.clone(), hint))
        else {
            let base = self.reached(here, &path, names, &reached, None);
            return self.build_update(at, base, items);
        };
        self.named(term, names);
        term
    }

    fn record_args(
        &mut self,
        of: RecordId,
        written: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> Vec<OpenTy> {
        let params = self
            .types
            .tables()
            .0
            .names()
            .symbols()
            .under::<TypeParamId>(of)
            .len();
        if !written.is_empty() {
            let ctx = Ctx {
                file: self.draft.file,
                scope: self.draft.scope,
                owner: self.draft.owner,
            };
            let mut given = self.types.read_type_args(Some(of.into()), written, ctx);
            given.resize_with(params, || self.types.fresh_one());
            return given;
        }
        let asked = hint.map(|hint| self.peel(hint));
        let same = asked.and_then(|asked| self.record_of(asked));
        match same {
            Some((asked, args)) if asked == of => args,
            Some(_) | None => self.types.args_of(of),
        }
    }

    fn build_update(
        &mut self,
        at: NodeRef,
        base: DraftTerm,
        items: InlineParts<'a, Item>,
    ) -> DraftTerm {
        if let Some(why) = self.cause(&[base]) {
            return self.broken(why, at, vec![base]);
        }
        let ty = self.ty_of(base);
        let inner = self.types.peel_refined(ty);
        match self.types.tables().1.ty(inner).fills() {
            Fills::Record(of, args) => {
                let args = args.to_vec();
                return self.build_record(at, (of, &args), items, Some(base));
            }
            Fills::Template(holes) => {
                let Some(of) = holes.fields_of() else {
                    let what = "the code fills a template whose holder states its holes, and the \
                                design does not";
                    return self.fail(error_code!(TypesCode::Template), at, what, vec![base]);
                };
                return self.fill_template(at, base, of, items);
            }
            Fills::Neither => {}
        }
        let said = self.types.said(ty);
        let what = fair_base::CitedText::new()
            .text("fields are given to a record, a variant or a value of a record, and this is a ")
            .then(&said);
        self.fail(error_code!(TypesCode::Mismatch), at, what, vec![base])
    }

    fn fill_template(
        &mut self,
        at: NodeRef,
        base: DraftTerm,
        holes: OpenTy,
        items: InlineParts<'a, Item>,
    ) -> DraftTerm {
        let holes = self.types.settle(holes);
        let (record, args) = match self.types.tables().1.ty(holes).holes_name() {
            HolesName::Fields(record, args) => (record, args),
            HolesName::Broken(why) => return self.broken(why, at, vec![base]),
            HolesName::Code | HolesName::Nothing => {
                let what = "a template's holes are the fields of a record";
                return self.fail(error_code!(TypesCode::Template), at, what, vec![base]);
            }
        };
        let holes = self.build_record(at, (record, &args), items, None);
        if let Some(why) = self.cause(&[holes]) {
            return self.broken(why, at, vec![base, holes]);
        }
        let ty = self.types.open_mut().base(Base::Text);
        self.lower_fill(base, holes, ty, at)
    }

    /// Builds a value of `from_text` record `record` (at type `record_ty`, with required text
    /// field `field`) from a written text `text` at `at`, bypassing field privacy and checking
    /// both the field's refinement and the record's invariant.
    pub(super) fn build_from_text(
        &mut self,
        at: NodeRef,
        record_ty: OpenTy,
        record: RecordId,
        field: FieldId,
        text: Box<str>,
    ) -> DraftTerm {
        let text_ty = self.types.open_mut().base(Base::Text);
        let lit = self.lower_text(text, text_ty, at);
        let args = self
            .types
            .tables()
            .1
            .ty(record_ty)
            .laid_out_at()
            .map_or_default(|(_, args)| args.to_vec());
        let asked = match self.slots(record, &args) {
            Ok(asked) => asked,
            Err(why) => return self.broken(why, at, vec![lit]),
        };
        let mut fields = Vec::with_capacity(asked.len());
        let mut given_lit = lit;
        for slot in &asked {
            if slot.field == field {
                let checked = self.coerce(lit, slot.ty);
                given_lit = checked;
                fields.push((
                    slot.field,
                    FieldSource::Given {
                        term: checked,
                        punned: false,
                    },
                ));
            } else {
                fields.push((slot.field, FieldSource::Default));
            }
        }
        if let Some(why) = self.cause(&[given_lit]) {
            return self.broken(why, at, vec![given_lit]);
        }
        let holder = self.types.open_mut().record(record, args);
        let ty = self.types.settle(holder);
        let term = self.lower_make(
            &[given_lit],
            Constructed::Record(record),
            Box::new([]),
            fields.into(),
            (ty, at),
        );
        self.owes_built(FieldOwner::Record(record), term, ty);
        term
    }

    pub(super) fn build_record(
        &mut self,
        at: NodeRef,
        (of, args): (RecordId, &[OpenTy]),
        items: InlineParts<'a, Item>,
        base: Option<DraftTerm>,
    ) -> DraftTerm {
        let asked = match self.slots(of, args) {
            Ok(asked) => asked,
            Err(why) => return self.broken(why, at, Vec::new()),
        };
        let filled = self.fill(at, of.symbol(), &asked, items, base);
        let has_private = asked
            .iter()
            .any(|slot| self.field_private(slot.field, at).is_some());
        if has_private {
            let symbols = self.types.tables().0.names().symbols();
            let span = self.types.tables().0.names().files().span(at);
            let what = fair_base::CitedText::new()
                .text("cannot construct ")
                .cite(symbols.path(of.symbol()))
                .text(" outside its folder because it has private fields");
            let why = Reported::new(error_code!(NamesCode::Private), span, what.into());
            let failed = self.broken(why, at, filled.parts);
            self.named(failed, filled.names);
            return failed;
        }
        let (fields, filled) = match self.complete(at, of.symbol(), &asked, filled) {
            Ok(complete) => complete,
            Err(failed) => return failed,
        };
        let holder = self.types.open_mut().record(of, args.to_vec());
        let ty = self.types.settle(holder);
        let term = self.lower_make(
            &filled.parts,
            Constructed::Record(of),
            filled.spreads.into(),
            fields.into(),
            (ty, at),
        );
        self.named(term, filled.names);
        self.owes_built(FieldOwner::Record(of), term, ty);
        term
    }

    fn owes_built(&mut self, of: FieldOwner, term: DraftTerm, ty: OpenTy) {
        self.asked_by(Arose::Built(of), |elab| elab.owes(term, ty, AskHow::Whole));
    }

    pub(super) fn build_variant(
        &mut self,
        at: NodeRef,
        variant: VariantId,
        items: impl Iterator<Item = InStore<'a, Item>> + Clone,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let (ty, args) = self.types.variant_ty(variant);
        if let Some(hint) = hint
            && !args.is_empty()
        {
            let _ = self.types.within(ty, hint);
        }
        let symbols = self.types.tables().0.names().symbols();
        let params = match symbols.enum_of(variant) {
            Some(owner) => symbols.under::<TypeParamId>(owner).to_vec(),
            None => Vec::new(),
        };
        let payload = match self.types.tables().0.sigs().payload(variant) {
            Ok(payload) => payload,
            Err(why) => return self.broken(why.clone(), at, Vec::new()),
        };
        let mut asked = Vec::new();
        for (field, stated) in payload {
            let name = self
                .types
                .tables()
                .0
                .names()
                .symbols()
                .get(field.symbol())
                .name()
                .clone();
            let stated = self.types.lift(stated);
            let ty = self.types.open_mut().subst(stated, &params, &args);
            asked.push(FieldAsked { field, name, ty });
        }
        let filled = self.fill(at, variant.symbol(), &asked, items, None);
        let (fields, filled) = match self.complete(at, variant.symbol(), &asked, filled) {
            Ok(complete) => complete,
            Err(failed) => return failed,
        };
        let ty = self.types.settle(ty);
        let term = self.lower_make(
            &filled.parts,
            Constructed::Variant(variant),
            filled.spreads.into(),
            fields.into(),
            (ty, at),
        );
        self.named(term, filled.names);
        self.owes_built(FieldOwner::Variant(variant), term, ty);
        term
    }

    pub(super) fn given(
        &mut self,
        at: NodeRef,
        (of, args): (RecordId, &[OpenTy]),
        items: InlineParts<'a, Item>,
        holder: Holder,
    ) -> Result<(DraftTerm, Vec<(FieldId, DraftTerm)>), DraftTerm> {
        let mut asked = self
            .slots(of, args)
            .map_err(|why| self.broken(why, at, Vec::new()))?;
        for slot in &mut asked {
            slot.ty = self.types.with_holes_of(slot.ty, holder);
        }
        let filled = self.fill(at, of.symbol(), &asked, items, None);
        let faulted = self.faulted(at, &filled);
        self.draft.build.settle_loose(filled.names);
        if let Some(term) = faulted {
            return Err(term);
        }
        let mut given = Vec::new();
        let mut fields = Vec::with_capacity(asked.len());
        for (slot, filling) in asked.iter().zip(&filled.slots) {
            let source = match *filling {
                FieldSlot::Given(from) => {
                    given.push((slot.field, from.term));
                    FieldSource::Given {
                        term: from.term,
                        punned: from.punned,
                    }
                }
                FieldSlot::Spread { spread, field } => {
                    if let Some(&value) = filled.spreads.get(spread) {
                        let node = self.node_of(value);
                        let term = self.field_named(value, field.symbol(), node);
                        given.push((slot.field, term));
                    }
                    FieldSource::Spread { spread, field }
                }
                FieldSlot::Open => FieldSource::Inherited(holder),
                FieldSlot::Faulted => continue,
            };
            fields.push((slot.field, source));
        }
        let record_ty = self.types.open_mut().record(of, args.to_vec());
        let ty = self.types.settle(record_ty);
        let value = self.lower_make(
            &filled.parts,
            Constructed::Record(of),
            filled.spreads.into(),
            fields.into(),
            (ty, at),
        );
        self.owes_built(FieldOwner::Record(of), value, ty);
        Ok((value, given))
    }

    /// Each field of the record `of` at `args`, with its type.
    ///
    /// # Errors
    /// The error of its own lines.
    pub(super) fn slots(
        &mut self,
        of: RecordId,
        args: &[OpenTy],
    ) -> Result<Vec<FieldAsked>, Reported> {
        let holder = self.types.open_mut().record(of, args.to_vec());
        let laid = match LaidOut::found(self.types.tables().0.names().layouts(), of) {
            Some(Ok(laid)) => laid.members().to_vec(),
            Some(Err(why)) => return Err(why.clone()),
            None => Vec::new(),
        };
        let mut asked = Vec::new();
        for member in laid {
            let field = member.member;
            let name = self
                .types
                .tables()
                .0
                .names()
                .symbols()
                .get(field.symbol())
                .name()
                .clone();
            let ty = self.types.field_ty(holder, &member);
            asked.push(FieldAsked { field, name, ty });
        }
        Ok(asked)
    }

    fn spread(
        &mut self,
        value: DraftTerm,
        asked: &[FieldAsked],
        holder: Sym,
    ) -> Result<Spread, DraftTerm> {
        let at = self.node_of(value);
        if let Some(why) = self.cause(&[value]) {
            return Err(self.broken(why, at, vec![value]));
        }
        let ty = self.ty_of(value);
        let Some((of, spread_args)) = self.record_of(ty) else {
            let said = self.types.said(ty);
            let what = fair_base::CitedText::new()
                .text("`...` takes the fields of a record's value, and this is a ")
                .then(&said);
            return Err(self.fail(error_code!(TypesCode::Mismatch), at, what, vec![value]));
        };
        let mut gives = match self.slots(of, &spread_args) {
            Ok(all) => all,
            Err(why) => return Err(self.broken(why, at, vec![value])),
        };
        gives.retain(|one| asked.iter().any(|slot| slot.field == one.field));
        if let Some(why) = gives
            .iter()
            .find_map(|slot| self.field_private(slot.field, at))
        {
            return Err(self.broken(why, at, vec![value]));
        }
        if gives.is_empty() {
            let symbols = self.types.tables().0.names().symbols();
            let what = fair_base::CitedText::new()
                .text("this spread gives ")
                .cite(symbols.path(holder))
                .text(" no field: it and ")
                .cite(symbols.path(of.symbol()))
                .text(" share none by a declared spread");
            return Err(self.fail(error_code!(TypesCode::Field), at, what, vec![value]));
        }
        Ok(Spread { value, gives })
    }

    fn no_field(
        &mut self,
        node: NodeRef,
        name: &Name,
        holder: Sym,
        parts: Vec<DraftTerm>,
    ) -> (DraftTerm, Named) {
        let miss = Miss::NoMember { of: holder };
        let why = self.types.tables().0.names().missed(node, name, miss);
        let named = Named::Missed(why.clone());
        (self.broken(why, node, parts), named)
    }

    fn fill(
        &mut self,
        at: NodeRef,
        holder: Sym,
        asked: &[FieldAsked],
        items: impl Iterator<Item = InStore<'a, Item>>,
        base: Option<DraftTerm>,
    ) -> ItemsGiven {
        let slot = |name: &Name| asked.iter().find(|slot| slot.name == *name);
        let holder_path = self.types.tables().0.names().symbols().path(holder);
        let skip_unknown = RecordId::of(holder).is_some_and(|record| {
            let names = self.types.tables().0.names();
            record.symbol().above(names.symbols()) == Some(names.bare().symbol())
                && LaidOut::found(names.layouts(), record)
                    .and_then(|res| res.as_ref().ok())
                    .is_some_and(fair_names::layout::Layout::is_open)
        });
        let mut with = Filling {
            elab: self,
            asked,
            holder,
            skip_unknown,
            written: BTreeMap::new(),
            spreads: Vec::new(),
            parts: Vec::new(),
            faults: Vec::new(),
            names: Vec::new(),
        };
        if let Some(base) = base {
            match with.elab.spread(base, asked, holder) {
                Ok(spread) => with.spreads.push(spread),
                Err(fault) => with.faults.push(fault),
            }
        }
        let mut ordered: Vec<InStore<'a, Item>> = items.collect();
        ordered.sort_by_cached_key(|item| {
            let ty = item.given().and_then(|name| slot(name).map(|slot| slot.ty));
            let of_member = ty.is_some_and(|ty| with.elab.asks_member(ty).is_some());
            (
                of_member,
                item.needs(&mut |path| with.elab.path_needs(path)),
            )
        });
        let outer = std::mem::take(&mut with.elab.draft.members);
        for item in ordered {
            item.fold(&mut with);
        }
        with.elab.draft.members = outer;
        let Filling {
            written,
            spreads,
            parts,
            mut faults,
            names,
            ..
        } = with;
        let mut slots = Vec::new();
        for slot in asked {
            if let Some(from) = written.get(&slot.field) {
                slots.push(FieldSlot::Given(*from));
                continue;
            }
            match self.spread_slot(at, &holder_path, slot, &spreads) {
                Ok(found) => slots.push(found),
                Err(fault) => {
                    faults.push(fault);
                    slots.push(FieldSlot::Faulted);
                }
            }
        }
        ItemsGiven {
            slots,
            spreads: spreads.iter().map(|spread| spread.value).collect(),
            parts,
            faults,
            names,
        }
    }

    fn spread_slot(
        &mut self,
        at: NodeRef,
        holder_path: &fair_base::NodePath,
        slot: &FieldAsked,
        spreads: &[Spread],
    ) -> Result<FieldSlot, DraftTerm> {
        let field = slot.field;
        let givers: Vec<(usize, DraftTerm, OpenTy)> = spreads
            .iter()
            .enumerate()
            .filter_map(|(place, spread)| {
                let given = spread.gives.iter().find(|given| given.field == field)?;
                Some((place, spread.value, given.ty))
            })
            .collect();
        let fault = match givers[..] {
            [] => return Ok(FieldSlot::Open),
            [(spread, value, given)] => match self.types.fit(given, slot.ty) {
                Fit::Fits(how) if how.is_same() => return Ok(FieldSlot::Spread { spread, field }),
                Fit::Fits(_) | Fit::Owed(_) | Fit::No(_) | Fit::Open(_) => {
                    let (had, want) = (self.types.said(given), self.types.said(slot.ty));
                    let field_path = self
                        .types
                        .tables()
                        .0
                        .names()
                        .symbols()
                        .path(slot.field.symbol());
                    let what = fair_base::CitedText::new()
                        .text("the spread gives the field ")
                        .cite(field_path)
                        .text(" as a ")
                        .then(&had)
                        .text(", and ")
                        .cite(holder_path.clone())
                        .text(" asks a ")
                        .then(&want)
                        .text(": write the field out");
                    let node = self.node_of(value);
                    self.fail(error_code!(TypesCode::Mismatch), node, what, Vec::new())
                }
                Fit::Error(why) => self.broken(why, at, Vec::new()),
            },
            [(_, one, _), (_, other, _), ..] => {
                let (one, other) = (self.ty_of(one), self.ty_of(other));
                let (one, other) = (self.types.said(one), self.types.said(other));
                let field_path = self
                    .types
                    .tables()
                    .0
                    .names()
                    .symbols()
                    .path(slot.field.symbol());
                let what = fair_base::CitedText::new()
                    .text("the field ")
                    .cite(field_path)
                    .text(" is given by two spreads, of a ")
                    .then(&one)
                    .text(" and of a ")
                    .then(&other)
                    .text(": write the field out to say which");
                self.fail(error_code!(TypesCode::Field), at, what, Vec::new())
            }
        };
        Err(fault)
    }

    fn complete(
        &mut self,
        at: NodeRef,
        holder: Sym,
        asked: &[FieldAsked],
        mut filled: ItemsGiven,
    ) -> Result<CompletedFields, DraftTerm> {
        let (mut fields, mut missing) = (Vec::new(), Vec::new());
        for (slot, filling) in asked.iter().zip(&filled.slots) {
            let field = slot.field;
            let from = match filling {
                FieldSlot::Given(given) => FieldSource::Given {
                    term: given.term,
                    punned: given.punned,
                },
                FieldSlot::Spread { spread, field } => FieldSource::Spread {
                    spread: *spread,
                    field: *field,
                },
                FieldSlot::Open if self.defaults.contains(&field) => FieldSource::Default,
                FieldSlot::Open => {
                    missing.push(slot.field);
                    continue;
                }
                FieldSlot::Faulted => continue,
            };
            fields.push((field, from));
        }
        if !missing.is_empty() {
            let symbols = self.types.tables().0.names().symbols();
            let mut what = fair_base::CitedText::new()
                .cite(symbols.path(holder))
                .text(" has the field ");
            for (at, field) in missing.iter().enumerate() {
                if at > 0 {
                    what = what.text(", ");
                }
                what = what.cite(symbols.path(field.symbol()));
            }
            what = what.text(", and nothing here gives it");
            let fault = self.fail(error_code!(TypesCode::Field), at, what, Vec::new());
            filled.faults.push(fault);
        }
        if let Some(term) = self.faulted(at, &filled) {
            self.named(term, filled.names);
            return Err(term);
        }
        Ok((fields, filled))
    }

    fn faulted(&mut self, at: NodeRef, filled: &ItemsGiven) -> Option<DraftTerm> {
        let first = *filled.faults.first()?;
        let why = self.cause(&[first])?;
        let parts = filled.parts.iter().chain(&filled.faults).copied().collect();
        Some(self.broken(why, at, parts))
    }
}

type CompletedFields = (Vec<(FieldId, FieldSource<Building>)>, ItemsGiven);
