//! Patterns, `is`, `match` and a function's cases.

use crate::codes::MatchesCode;
use fair_base::Name;
use fair_lang_base::{Diag, Reported, error_code};
use fair_lang_derive::Group;
use fair_names::layout::asked::MemberKey;
use fair_names::path_at::PathAt;
use fair_names::scope::Named;
use fair_names::scope::missing::Miss;
use fair_names::symbols::{
    EnumId, FieldId, FieldOwner, Group as _, RecordId, SubsetId, Sym, VariantId,
};
use fair_syntax::{
    Case, CollectionKind, Each, Expr, FieldPatFold, FieldPats, InStore, InlineParts, Needs, Node,
    NodeRef, NumPat, Pat as SyntaxPat, PatFold, Path, Rest, Signed,
};
use fair_terms::{
    Arm, Building, BuiltLocal, BuiltPat, Constructed, Fact, Pat, PatNum, Test, Written,
};
use fair_types::codes::TypesCode;
use fair_types::fit::compare::Compared;
use fair_types::kind::{Base, OpenTy, TextRead, Ty};
use fair_types::num::NumType;
use fair_types::read::LocalKind;

use crate::elab::{Elab, InferFact};
use crate::expr::DraftTerm;
use crate::leaving::Leaves;
use crate::reach::Reached;

type PatternBinding = (Name, BuiltLocal);

pub(super) struct Matched {
    pub(super) id: BuiltPat,
    pub(super) takes: OpenTy,
    pub(super) leaves: Leaves,
    pub(super) binds: Vec<PatternBinding>,
    pub(super) failed: Option<Reported>,
    /// The variant a named pattern's path resolved to, which is the event
    /// a pattern of a rule's occasion takes.
    pub(super) event: Option<VariantId>,
}

struct PatternFields {
    fields: Vec<(FieldId, BuiltPat)>,
    names: Vec<(NodeRef, Named)>,
    binds: Vec<PatternBinding>,
    failed: Option<Reported>,
    total: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
enum Kinded {
    Built(FieldOwner),
    Subset(SubsetId),
}

impl<'a> Elab<'_, 'a> {
    fn built_pat(
        &mut self,
        owner: FieldOwner,
        at: NodeRef,
        fields: Option<InStore<'a, FieldPats>>,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        match owner {
            FieldOwner::Record(id) => self.record_pat(at, id, fields, names, subject),
            FieldOwner::Variant(id) => self.variant_pat(at, id, fields, names, subject),
        }
    }

    fn matched(
        &mut self,
        kind: Pat<Building>,
        at: NodeRef,
        names: Vec<(NodeRef, Named)>,
        takes: OpenTy,
        leaves: Leaves,
    ) -> Matched {
        let id = self.draft.build.pat(kind, at, names, takes, leaves.rest());
        Matched {
            id,
            takes,
            leaves,
            binds: Vec::new(),
            failed: None,
            event: None,
        }
    }

    fn test(
        &mut self,
        at: NodeRef,
        test: Test<Building>,
        (subject, of, compared): (OpenTy, OpenTy, Compared),
        (names, takes, leaves): (Vec<(NodeRef, Named)>, OpenTy, Leaves),
    ) -> Matched {
        match self.matchable(at, subject, of, compared) {
            Ok(plain) => {
                let id = self.lower_test_pat(test, plain, at, names, takes, leaves);
                Matched {
                    id,
                    takes,
                    leaves,
                    binds: Vec::new(),
                    failed: None,
                    event: None,
                }
            }
            Err(why) => self.no_pat(why, at, subject),
        }
    }

    fn no_pat(&mut self, why: Reported, at: NodeRef, subject: OpenTy) -> Matched {
        let kind = Pat::Error(why.clone());
        let mut made = self.matched(kind, at, Vec::new(), subject, Leaves::Unsaid);
        made.failed = Some(why);
        made
    }

    fn bad_pat(
        &mut self,
        at: NodeRef,
        what: impl Into<fair_lang_base::Message>,
        subject: OpenTy,
    ) -> Matched {
        let span = self.types.tables().0.names().files().span(at);
        let why = Reported::new(error_code!(TypesCode::Pattern), span, what.into());
        self.no_pat(why, at, subject)
    }

    fn never(
        &mut self,
        at: NodeRef,
        what: impl Into<fair_base::CitedText<fair_base::Cited>>,
        subject: OpenTy,
    ) -> Matched {
        let said = self.types.said(subject);
        let what = fair_base::CitedText::new()
            .text("this pattern never matches: ")
            .then(&what.into())
            .text(", and what is matched is a ")
            .then(&said);
        self.bad_pat(at, what, subject)
    }

    pub(super) fn arms_of(&mut self, ty: OpenTy) -> Vec<OpenTy> {
        let ty = self.types.settle(ty);
        let read = self.types.tables().1.ty(ty);
        let mut arms: Vec<OpenTy> = read.arms_of().into_iter().map(Ty::id).collect();
        if read.holds_none() {
            arms.push(self.types.open_mut().none());
        }
        arms
    }

    pub(super) fn arms_left(&mut self, subject: OpenTy, variant: VariantId) -> Option<OpenTy> {
        let whole = self.types.peel_refined(subject);
        self.types.tables().1.sum_arms_of(whole)?;
        let (mut left, mut split) = (Vec::new(), false);
        for arm in self.arms_of(whole) {
            let bare = self.types.peel_refined(arm);
            let holds = (self.types.tables().1.ty(bare))
                .holds_variant(variant, self.types.tables().0.names().symbols());
            if holds {
                split = true;
                left.extend(self.types.variant_split(bare, variant, false));
            } else {
                left.push(arm);
            }
        }
        match (split, &left[..]) {
            (false, _) | (true, []) => None,
            (true, [one]) => Some(*one),
            (true, _) => Some(self.types.open_mut().sum(left)),
        }
    }

    /// The type of the values of `left` that are of `rest` too, both what
    /// cases leave of one subject: `left` where no type says them apart.
    fn left_in_both(&mut self, left: OpenTy, rest: OpenTy) -> OpenTy {
        let mut both = Vec::new();
        for arm in self.arms_of(left) {
            if self.types.within(arm, rest) {
                both.push(arm);
                continue;
            }
            let bare = self.types.peel_refined(arm);
            let held = (self.types.ways(bare))
                .ok()
                .and_then(|ways| ways.enumerated());
            if let Some((of, held)) = held {
                let symbols = self.types.tables().0.names().symbols();
                let rest = self.types.tables().1.ty(rest);
                let kept: Vec<VariantId> = (held.iter().copied())
                    .filter(|one| rest.takes_variant(*one, symbols))
                    .collect();
                if kept.len() < held.len() {
                    if !kept.is_empty() {
                        both.push(self.types.of_variants(bare, of, kept).unwrap_or(arm));
                    }
                    continue;
                }
            }
            if self.types.apart(arm, rest).disjoint() != Ok(true) {
                both.push(arm);
            }
        }
        match both[..] {
            [] => left,
            [one] => one,
            _ => self.types.open_mut().sum(both),
        }
    }

    pub(super) fn pattern(&mut self, pat: Node<'a, SyntaxPat>, subject: OpenTy) -> Matched {
        self.pattern_after(pat, subject, None)
    }

    fn pattern_after(
        &mut self,
        pat: Node<'a, SyntaxPat>,
        subject: OpenTy,
        left: Option<OpenTy>,
    ) -> Matched {
        let at = pat.at();
        let subject = self.types.settle(subject);
        let left = left.map(|left| self.types.settle(left));
        if let Some(why) =
            (self.rests_on(subject)).or_else(|| left.and_then(|left| self.rests_on(left)))
        {
            return self.no_pat(why, at, subject);
        }
        pat.fold(&mut Matching {
            elab: self,
            at,
            subject,
            left,
        })
    }

    /// The error `ty` rests on, where it rests on one.
    fn rests_on(&self, ty: OpenTy) -> Option<Reported> {
        self.types.tables().1.ty(ty).rests_on().cloned()
    }

    /// The named pattern `pat`, of `path` with `fields`, over the settled
    /// `subject`, whose path `resolved` reached: a pattern of a transition's
    /// `on` or a rule's occasion, whose path its reader resolved to tell an
    /// event from an op. Over a subject that rests on an error it reads as
    /// that error, and its names rest on it.
    pub(super) fn event_pat(
        &mut self,
        pat: Node<'a, SyntaxPat>,
        named: (&PathAt, Option<InStore<'a, FieldPats>>),
        resolved: (Vec<(NodeRef, Named)>, Reached),
        subject: OpenTy,
    ) -> Matched {
        if let Some(why) = self.rests_on(subject) {
            return self.no_pat(why, pat.at(), subject);
        }
        self.named_reached(pat.at(), named, resolved, subject)
    }

    fn retake(&mut self, made: &Matched) {
        self.draft
            .build
            .retake_pat(made.id, made.takes, made.leaves.rest());
    }

    fn binding(&mut self, name: Node<'a, Name>, subject: OpenTy) -> Matched {
        let at = name.at();
        let written = name.name().clone();
        let (local, declares) = self.local(&written, subject, LocalKind::Pattern, at);
        let names = vec![(at, declares)];
        let mut made = self.matched(Pat::Bind(local), at, names, subject, Leaves::Nothing);
        made.binds.push((written, local));
        made
    }

    fn literal(
        &mut self,
        at: NodeRef,
        written: Written<Building>,
        of: OpenTy,
        what: &str,
        subject: OpenTy,
    ) -> Matched {
        match self.types.apart(subject, of).disjoint() {
            Ok(false) => {
                let read = (Vec::new(), subject, Leaves::Unsaid);
                self.test(
                    at,
                    Test::Written(written),
                    (subject, of, Compared::Values),
                    read,
                )
            }
            Ok(true) => self.never(at, what, subject),
            Err(why) => self.no_pat(why, at, subject),
        }
    }

    fn in_type(
        &mut self,
        at: NodeRef,
        bind: Option<Node<'a, Name>>,
        ty: Node<'a, Expr>,
        subject: OpenTy,
    ) -> Matched {
        let Some(of) = self.as_type(ty) else {
            let what = "a type is meant after `∈` in a pattern";
            return self.bad_pat(at, what, subject);
        };
        match self.types.apart(subject, of).disjoint() {
            Ok(false) => {}
            Ok(true) => {
                let said = self.types.said(of);
                return self.never(
                    at,
                    fair_base::CitedText::new().text("it takes a ").then(&said),
                    subject,
                );
            }
            Err(why) => return self.no_pat(why, at, subject),
        }
        let takes = if self.types.within(of, subject) {
            of
        } else {
            subject
        };
        let (mut matched_arms, mut left) = (Vec::new(), Vec::new());
        for arm in self.arms_of(subject) {
            if self.types.within(arm, of) {
                matched_arms.push(arm);
            } else {
                left.push(arm);
            }
        }
        let leaves = if matched_arms.is_empty() {
            Leaves::Unsaid
        } else if left.is_empty() {
            Leaves::Nothing
        } else {
            Leaves::Is(self.types.open_mut().sum(left))
        };
        let mut names = Vec::new();
        let mut binds = Vec::new();
        let bound_local = bind.map(|name| {
            let bind_at = name.at();
            let written = name.name().clone();
            let (local, declares) = self.local(&written, takes, LocalKind::Pattern, bind_at);
            names.push((bind_at, declares));
            binds.push((written, local));
            local
        });
        let read = (names, takes, leaves);
        let mut made = self.test(
            at,
            Test::InType(bound_local, of),
            (subject, of, Compared::Type),
            read,
        );
        if made.failed.is_none() {
            made.binds = binds;
        }
        made
    }

    fn number_pat(&mut self, at: NodeRef, number: InStore<'a, NumPat>, subject: OpenTy) -> Matched {
        let read =
            |elab: &mut Self, signed: InStore<'a, Signed>| -> Result<(PatNum, OpenTy), Reported> {
                let (value, unit, ty) = elab.numeral(at, signed.number(), signed.unit())?;
                let number = Self::pat_num(signed.negative(), value, unit);
                Ok((number, ty))
            };
        let low = read(self, number.low());
        let high = number.high().map(|high| read(self, high)).transpose();
        let (low, of, high) = match (low, high) {
            (Ok((low, of)), Ok(high)) => (low, of, high),
            (Err(why), _) | (_, Err(why)) => return self.no_pat(why, at, subject),
        };
        let (had, kind) = (
            self.types.tables().1.num(subject),
            self.types.tables().1.num(of),
        );
        let orders = match (&had, &kind) {
            (NumType::Is(had), NumType::Is(kind)) => had.order(*kind).is_ok(),
            (NumType::Not | NumType::Open(_) | NumType::Error(_), _) => {
                match self.types.apart(subject, of).disjoint() {
                    Ok(apart) => !apart,
                    Err(why) => return self.no_pat(why, at, subject),
                }
            }
            (NumType::Is(_), NumType::Not | NumType::Open(_) | NumType::Error(_)) => false,
        };
        let other = high.and_then(
            |(_, other)| match (&kind, self.types.tables().1.num(other)) {
                (NumType::Is(kind), NumType::Is(other)) => Some((*kind, other)),
                (NumType::Is(_), NumType::Not | NumType::Open(_) | NumType::Error(_))
                | (NumType::Not | NumType::Open(_) | NumType::Error(_), _) => None,
            },
        );
        let ordered = other.is_none_or(|(kind, other)| kind.order(other).is_ok());
        if !orders || !ordered {
            let said = self.types.said(of);
            return self.never(
                at,
                fair_base::CitedText::new().text("it is a ").then(&said),
                subject,
            );
        }
        let test = Test::Number(low, high.map(|(high, _)| high));
        let read = (Vec::new(), subject, Leaves::Unsaid);
        self.test(at, test, (subject, of, Compared::Values), read)
    }

    fn any_of(&mut self, at: NodeRef, alts: Each<'a, SyntaxPat>, subject: OpenTy) -> Matched {
        let each: Vec<Matched> = alts.map(|alt| self.pattern(alt, subject)).collect();
        if let Some(why) = each.iter().find_map(|one| one.failed.clone()) {
            return self.no_pat(why, at, subject);
        }
        if each.iter().any(|one| !one.binds.is_empty()) {
            let what = "a pattern that is one of several binds no name";
            return self.bad_pat(at, what, subject);
        }
        let mut takes = each.first().map(|one| one.takes);
        for one in each.iter().skip(1) {
            takes = match takes.map(|takes| self.joined(takes, one.takes)) {
                Some(Ok(Some(both))) => Some(both),
                Some(Ok(None) | Err(_)) | None => None,
            };
        }
        let takes = match takes {
            Some(takes) if self.types.within(takes, subject) => takes,
            Some(_) | None => subject,
        };
        let ids = each.iter().map(|one| one.id).collect();
        self.matched(Pat::Any(ids), at, Vec::new(), takes, Leaves::Unsaid)
    }

    fn list_pat(
        &mut self,
        at: NodeRef,
        list: Each<'a, SyntaxPat>,
        rest: Option<InStore<'a, Rest>>,
        subject: OpenTy,
    ) -> Matched {
        let subject = self.types.settle(subject);
        let arm = (self.types.tables().1.ty(subject))
            .collection_arm(CollectionKind::List)
            .map(|(one, member)| (one.id(), member));
        let Some((whole, of)) = arm else {
            return self.never(at, "it takes a list", subject);
        };
        let matched = subject;
        let subject = whole;
        let items: Vec<Matched> = list.map(|item| self.pattern(item, of)).collect();
        let rest = rest.map(|rest| {
            rest.fold(&mut Matching {
                elab: self,
                at,
                subject,
                left: None,
            })
        });
        let all = || items.iter().chain(&rest);
        if let Some(why) = all().find_map(|one| one.failed.clone()) {
            return self.no_pat(why, at, subject);
        }
        let binds: Vec<PatternBinding> = all().flat_map(|one| one.binds.clone()).collect();
        let test = Test::List(
            items.iter().map(|one| one.id).collect(),
            rest.as_ref().map(|rest| rest.id),
        );
        let read = (Vec::new(), subject, Leaves::Unsaid);
        let mut made = self.test(at, test, (matched, subject, Compared::Type), read);
        if made.failed.is_none() {
            made.binds = binds;
        }
        made
    }

    fn tuple_pat(&mut self, at: NodeRef, pats: Each<'a, SyntaxPat>, subject: OpenTy) -> Matched {
        let subject = self.types.settle(subject);
        let pat_nodes: Vec<Node<'a, SyntaxPat>> = pats.collect();
        let arity = pat_nodes.len();
        let arm = self
            .types
            .tables()
            .1
            .ty(subject)
            .tuple_arm(arity)
            .map(|(one, elems)| (one.id(), elems.to_vec()));
        let Some((whole, elems)) = arm else {
            let msg = format!("it takes a {arity}-element tuple");
            return self.never(at, msg.as_str(), subject);
        };
        let items: Vec<Matched> = pat_nodes
            .into_iter()
            .zip(elems)
            .map(|(pat, elem_ty)| self.pattern(pat, elem_ty))
            .collect();
        if let Some(why) = items.iter().find_map(|one| one.failed.clone()) {
            return self.no_pat(why, at, whole);
        }
        let all_total = items.iter().all(|one| one.leaves.total());
        let left: Vec<OpenTy> = self
            .arms_of(subject)
            .into_iter()
            .filter(|&a| !self.types.within(a, whole))
            .collect();
        let leaves = match (all_total, left.is_empty()) {
            (true, true) => Leaves::Nothing,
            (true, false) => Leaves::Is(self.types.open_mut().sum(left)),
            (false, _) => Leaves::Unsaid,
        };
        let binds: Vec<PatternBinding> = items.iter().flat_map(|one| one.binds.clone()).collect();
        let test = Test::Tuple(items.iter().map(|one| one.id).collect());
        let read = (Vec::new(), whole, leaves);
        let mut made = self.test(at, test, (subject, whole, Compared::Type), read);
        if made.failed.is_none() {
            made.binds = binds;
        }
        made
    }

    fn named_pat(
        &mut self,
        at: NodeRef,
        path: InStore<'a, Path>,
        fields: Option<InStore<'a, FieldPats>>,
        subject: OpenTy,
    ) -> Matched {
        let path = PathAt::of(path);
        let resolved = self.resolve(at, &path, Some(subject));
        self.named_reached(at, (&path, fields), resolved, subject)
    }

    /// The named pattern at `at`, of `path` with `fields`, whose path
    /// `resolved` reached over `subject`.
    pub(super) fn named_reached(
        &mut self,
        at: NodeRef,
        (path, fields): (&PathAt, Option<InStore<'a, FieldPats>>),
        (names, reached): (Vec<(NodeRef, Named)>, Reached),
        subject: OpenTy,
    ) -> Matched {
        let found = (reached.symbol())
            .and_then(|found| self.types.tables().0.names().layouts().named(found).ok());
        match found.and_then(Kinded::of) {
            Some(Kinded::Built(owner)) => {
                let mut made = self.built_pat(owner, at, fields, names, subject);
                made.event = reached.symbol().and_then(VariantId::of);
                return made;
            }
            Some(Kinded::Subset(subset)) if fields.is_none() => {
                return self.subset_pat(at, subset, names, subject);
            }
            Some(Kinded::Subset(_)) | None => {}
        }
        let term = self.reached(at, path, names, &reached, Some(subject));
        if let Some(why) = self.cause(&[term]) {
            return self.no_pat(why, at, subject);
        }
        if fields.is_some() {
            let what = "fields are asked of a variant or a record, and this names a value";
            return self.bad_pat(at, what, subject);
        }
        let of = self.ty_of(term);
        match self.types.apart(subject, of).disjoint() {
            Ok(false) => {
                let read = (Vec::new(), subject, Leaves::Unsaid);
                self.test(at, Test::Value(term), (subject, of, Compared::Values), read)
            }
            Ok(true) => {
                let said = self.types.said(of);
                self.never(
                    at,
                    fair_base::CitedText::new().text("it is a ").then(&said),
                    subject,
                )
            }
            Err(why) => self.no_pat(why, at, subject),
        }
    }

    fn field_pats(
        &mut self,
        fields: Option<InStore<'a, FieldPats>>,
        holder: Sym,
        takes: OpenTy,
    ) -> PatternFields {
        let mut asked = PatternFields {
            fields: Vec::new(),
            names: Vec::new(),
            binds: Vec::new(),
            failed: None,
            total: true,
        };
        let each = fields
            .into_iter()
            .flat_map(|fields: InStore<'a, FieldPats>| fields.fields());
        for field in each {
            let (node, name) = field.member();
            let read = self.types.member(takes, MemberKey::Name(name));
            let read = read.and_then(|read| read.joined(|a, b| self.joined(a, b)));
            let found = match read {
                Ok(joined) => {
                    let private = std::iter::once(joined.first)
                        .chain(joined.rest.iter().copied())
                        .find_map(|f| self.field_private(f, node));
                    if let Some(why) = private {
                        asked.failed.get_or_insert_with(|| why.clone());
                        asked.names.push((node, Named::Missed(why)));
                        None
                    } else {
                        Some((joined.first, joined.ty))
                    }
                }
                Err(unread) => {
                    let miss = if unread.no_member() {
                        Miss::NoMember { of: holder }
                    } else {
                        let at = self.types.tables().0.names().files().span(node);
                        let written =
                            MemberKey::Name(name).said(self.types.tables().0.names().symbols());
                        unread.miss_by_name(takes, &written, at, &mut |ty| self.types.said(ty))
                    };
                    let why = self.types.tables().0.names().missed(node, name, miss);
                    asked.failed.get_or_insert_with(|| why.clone());
                    let named = Named::Missed(why);
                    asked.names.push((node, named));
                    None
                }
            };
            field.fold(&mut FieldRead {
                elab: &mut *self,
                asked: &mut asked,
                node,
                takes,
                found,
            });
        }
        asked
    }

    fn variant_pat(
        &mut self,
        at: NodeRef,
        variant: VariantId,
        fields: Option<InStore<'a, FieldPats>>,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        let of = self.types.tables().0.names().symbols().enum_of(variant);
        let all = of.map(|of| {
            self.types
                .tables()
                .0
                .names()
                .symbols()
                .variants(of)
                .to_vec()
        });
        let mut takes = None;
        for one in self.arms_of(subject) {
            let one = self.types.peel_refined(one);
            let found = if self
                .types
                .tables()
                .1
                .ty(one)
                .holds_variant(variant, self.types.tables().0.names().symbols())
            {
                Some(match (of, &all) {
                    (Some(of), Some(all)) => (self.types.of_variants(one, of, vec![variant]))
                        .unwrap_or_else(|| {
                            self.types
                                .open_mut()
                                .variants(of, Vec::new(), vec![variant], all)
                        }),
                    _ => self.types.open_mut().arm(variant),
                })
            } else if self.types.tables().1.var_of(one).is_some() {
                let (_, args) = self.types.variant_ty(variant);
                Some(match (of, &all) {
                    (Some(of), Some(all)) => {
                        self.types.open_mut().variants(of, args, vec![variant], all)
                    }
                    _ => self.types.open_mut().arm(variant),
                })
            } else {
                None
            };
            if found.is_some() {
                takes = found;
                break;
            }
        }
        let Some(takes) = takes else {
            let path = self
                .types
                .tables()
                .0
                .names()
                .symbols()
                .path(variant.symbol());
            return self.never(
                at,
                fair_base::CitedText::new()
                    .text("it takes the variant ")
                    .cite(path),
                subject,
            );
        };
        let asked = self.field_pats(fields, variant.symbol(), takes);
        let left = match self.types.variant_split(subject, variant, false) {
            Some(rest) => Some(rest),
            None => self.arms_left(subject, variant),
        };
        let leaves = match (asked.total, left) {
            (true, Some(rest)) => Leaves::Is(rest),
            (true, None) if self.types.within(subject, takes) => Leaves::Nothing,
            (true | false, _) => Leaves::Unsaid,
        };
        let test = Test::Arm(Constructed::Variant(variant), asked.fields.into());
        let mut all = names;
        all.extend(asked.names);
        let mut made = self.test(
            at,
            test,
            (subject, takes, Compared::Type),
            (all, takes, leaves),
        );
        if made.failed.is_none() {
            (made.binds, made.failed) = (asked.binds, asked.failed);
        }
        made
    }

    pub(super) fn record_pat(
        &mut self,
        at: NodeRef,
        of: RecordId,
        fields: Option<InStore<'a, FieldPats>>,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        let (mut arms, mut left) = (Vec::new(), Vec::new());
        for arm in self.arms_of(subject) {
            let args = self.types.args_of(of);
            let asked = self.types.open_mut().record(of, args);
            if self.types.within(arm, asked) {
                arms.push(arm);
            } else {
                left.push(arm);
            }
        }
        if arms.first().and_then(|arm| self.record_of(*arm)).is_none() {
            let path = self.types.tables().0.names().symbols().path(of.symbol());
            return self.never(
                at,
                fair_base::CitedText::new()
                    .text("it takes the record ")
                    .cite(path),
                subject,
            );
        }
        let takes = self.types.open_mut().sum(arms);
        let asked = self.field_pats(fields, of.symbol(), takes);
        let leaves = match (asked.total, left.is_empty()) {
            (true, true) => Leaves::Nothing,
            (true, false) => Leaves::Is(self.types.open_mut().sum(left)),
            (false, _) => Leaves::Unsaid,
        };
        let test = Test::Arm(Constructed::Record(of), asked.fields.into());
        let mut all = names;
        all.extend(asked.names);
        let mut made = self.test(
            at,
            test,
            (subject, takes, Compared::Type),
            (all, takes, leaves),
        );
        if made.failed.is_none() {
            (made.binds, made.failed) = (asked.binds, asked.failed);
        }
        made
    }

    pub(super) fn subset_in(
        &mut self,
        subset: SubsetId,
        ty: OpenTy,
    ) -> Option<(EnumId, Vec<VariantId>, OpenTy)> {
        let symbols = self.types.tables().0.names().symbols();
        let (of, held) = self
            .types
            .tables()
            .0
            .names()
            .layouts()
            .held(symbols, subset)
            .ok()?;
        let held = held.to_vec();
        let ty = self.types.settle(ty);
        let values = self.types.of_variants(ty, of, held.clone())?;
        Some((of, held, values))
    }

    fn subset_pat(
        &mut self,
        at: NodeRef,
        subset: SubsetId,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        let Some((_, held, takes)) = self.subset_in(subset, subject) else {
            let path = self
                .types
                .tables()
                .0
                .names()
                .symbols()
                .path(subset.symbol());
            return self.never(
                at,
                fair_base::CitedText::new()
                    .text("it takes the subset ")
                    .cite(path),
                subject,
            );
        };
        let subject = self.types.peel_refined(subject);
        let leaves = match self.types.split_enum(subject, &held) {
            Some(split) => split.left.map_or(Leaves::Nothing, Leaves::Is),
            None => Leaves::Unsaid,
        };
        let read = (names, takes, leaves);
        self.test(
            at,
            Test::InType(None, takes),
            (subject, takes, Compared::Type),
            read,
        )
    }

    pub(super) fn is(
        &mut self,
        at: NodeRef,
        subject: Node<'a, Expr>,
        pat: Node<'a, SyntaxPat>,
    ) -> DraftTerm {
        let subject = self.infer(subject, None);
        if let Some(why) = self.cause(&[subject]) {
            return self.broken(why, at, vec![subject]);
        }
        let ty = self.ty_of(self.bare(subject));
        let matched = self.pattern(pat, ty);
        if let Some(why) = matched.failed {
            return self.broken(why, at, vec![subject]);
        }
        self.draft.pending.extend(matched.binds);
        let truth = self.types.open_mut().base(Base::Bool);
        self.lower_is(subject, matched.id, truth, at)
    }

    pub(super) fn choice(
        &mut self,
        at: NodeRef,
        subject: Node<'a, Expr>,
        arms: InlineParts<'a, Case>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let subject = self.infer(subject, None);
        let cases: Vec<Result<InStore<'a, Case>, &Reported>> = arms.map(Ok).collect();
        self.arms(at, vec![subject], &cases, hint, false)
    }

    pub(super) fn cases(
        &mut self,
        at: NodeRef,
        params: &[BuiltLocal],
        cases: &[Result<InStore<'a, Case>, &Reported>],
        want: Option<OpenTy>,
    ) -> DraftTerm {
        let subjects = params
            .iter()
            .map(|param| self.read_local(at, *param))
            .collect();
        self.arms(at, subjects, cases, want, true)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one pass over the cases, which share what the cases above left"
    )]
    fn arms(
        &mut self,
        at: NodeRef,
        subjects: Vec<DraftTerm>,
        cases: &[Result<InStore<'a, Case>, &Reported>],
        want: Option<OpenTy>,
        checked: bool,
    ) -> DraftTerm {
        if let Some(why) = self.cause(&subjects) {
            return self.broken(why, at, subjects);
        }
        let narrowed: Vec<OpenTy> = subjects
            .iter()
            .map(|subject| self.ty_of(*subject))
            .collect();
        let tys: Vec<OpenTy> = subjects
            .iter()
            .map(|subject| self.ty_of(self.bare(*subject)))
            .collect();
        let truth = self.types.open_mut().base(Base::Bool);
        let (mut read, mut nodes) = (Vec::new(), Vec::new());
        let mut faults: Vec<DraftTerm> = Vec::new();
        let mut parts = subjects.clone();
        let mut left: Option<OpenTy> = None;
        let mut passed: Vec<InferFact> = Vec::new();
        for case in cases {
            let case = match case {
                Ok(case) => *case,
                Err(why) => {
                    faults.push(self.broken((*why).clone(), at, Vec::new()));
                    continue;
                }
            };
            let node = case.then().at();
            let mut written: Vec<Node<'a, SyntaxPat>> = case.pats().collect();
            if tys.is_empty() && case.is_catch_all() {
                written.clear();
            }
            if !written.is_empty() && written.len() != tys.len() {
                let what = fair_base::CitedText::new()
                    .text("a case matches ")
                    .text(&tys.len().to_string())
                    .text(" values here, and this one has ")
                    .text(&written.len().to_string())
                    .text(" patterns");
                faults.push(self.fail(error_code!(TypesCode::Arity), node, what, Vec::new()));
                continue;
            }
            let matched: Vec<Matched> = written
                .iter()
                .zip(&tys)
                .map(|(pat, ty)| self.pattern_after(*pat, *ty, left))
                .collect();
            if let Some(why) = matched.iter().find_map(|one| one.failed.clone()) {
                faults.push(self.broken(why, node, Vec::new()));
                continue;
            }
            let case_pats: Box<[BuiltPat]> = matched.iter().map(|one| one.id).collect();
            let paired: Box<[(DraftTerm, BuiltPat)]> = subjects
                .iter()
                .copied()
                .zip(case_pats.iter().copied())
                .collect();
            let mut facts: Vec<InferFact> = passed.clone();
            if !paired.is_empty() {
                facts.push(Fact::Takes(paired.clone()));
            }
            for (place, subject) in subjects.iter().enumerate() {
                let read = matched
                    .get(place)
                    .map(|one| (one.takes, one.leaves.total()));
                let ty = match (read, left) {
                    (Some((_, true)) | None, Some(left)) => Some(left),
                    (Some((takes, _)), _) => Some(takes),
                    (None, None) => None,
                };
                facts.extend(ty.and_then(|ty| self.fact(*subject, ty)));
            }
            let mut names: Vec<PatternBinding> =
                matched.iter().flat_map(|one| one.binds.clone()).collect();
            let when = case.when().map(|when| {
                let (when, bound) = self.scoped(names.clone(), facts.clone(), |elab| {
                    elab.tested(|elab| elab.check(when, truth))
                });
                names.extend(bound);
                facts.extend(self.learn(when, true));
                when
            });
            parts.extend(when);
            passed.push(Fact::Passed(paired, when));
            if let ([one], None) = (&matched[..], &when)
                && let Some(rest) = one.leaves.rest()
            {
                left = Some(left.map_or(rest, |left| self.left_in_both(left, rest)));
            }
            nodes.push(node);
            read.push(CaseRead {
                then: case.then(),
                pats: case_pats,
                when,
                names,
                facts,
            });
        }
        let CaseValues {
            values,
            gives: Some(gives),
            faults: unlike,
        } = self.case_values(&read, want, checked)
        else {
            let what = "a match has a case for each value, and this one has none";
            parts.extend(faults);
            return self.fail(error_code!(TypesCode::Form), at, what, parts);
        };
        faults.extend(unlike);
        parts.extend(&values);
        let mut arms: Vec<Arm<Building>> = read
            .into_iter()
            .zip(values)
            .map(|(case, value)| Arm {
                pats: case.pats,
                when: case.when,
                value,
                unreached: None,
                undecided: None,
            })
            .collect();
        if faults.is_empty() && self.cause(&parts).is_none() {
            let stated = self.draft.build.uncovered(&tys, &arms, &mut self.types);
            let covered = self
                .draft
                .build
                .uncovered(&narrowed, &arms, &mut self.types);
            if let Ok(stated) = &stated {
                for place in stated.unreached() {
                    let node = nodes.get(place).copied().unwrap_or(at);
                    let what = "no value reaches this case: the cases above it take every value \
                                it takes";
                    let span = self.types.tables().0.names().files().span(node);
                    if let Some(arm) = arms.get_mut(place) {
                        arm.unreached = Some(Diag::new(MatchesCode::Shadowed, span, what.into()));
                    }
                }
            }
            let fault = match covered {
                Ok(covered) => match (covered.missing(), covered.undecided()) {
                    (Ok(None), _) => None,
                    (Ok(Some(_)), Some(place)) => {
                        let node = nodes.get(place).copied().unwrap_or(at);
                        let what = "undecided: whether the cases cover every value rests on this \
                                    case, which takes an arm only in part";
                        let span = self.types.tables().0.names().files().span(node);
                        if let Some(arm) = arms.get_mut(place) {
                            arm.undecided =
                                Some(Diag::new(MatchesCode::Undecided, span, what.into()));
                        }
                        None
                    }
                    (Ok(Some(missing)), None) => {
                        let span = self.types.tables().0.names().files().span(at);
                        Some(Reported::new(
                            error_code!(MatchesCode::Uncovered),
                            span,
                            missing.into(),
                        ))
                    }
                    (Err(why), _) => Some(why.clone()),
                },
                Err(why) => Some(why),
            };
            if let Some(why) = fault {
                faults.push(self.broken(why, at, Vec::new()));
            }
        }
        if !checked {
            for arm in &mut arms {
                arm.value = self.coerce(arm.value, gives);
            }
            parts.extend(arms.iter().map(|arm| arm.value));
        }
        parts.extend(faults.iter().copied());
        if let Some(why) = faults.first().and_then(|first| self.cause(&[*first])) {
            return self.broken(why, at, parts);
        }
        let gives = self.types.settle(gives);
        self.lower_match(&parts, subjects.into(), arms.into(), gives, at)
    }

    /// The value of each case and the one type of them all. Where no type is asked,
    /// a value that needs to be told is read by those that need less.
    fn case_values(
        &mut self,
        cases: &[CaseRead<'a>],
        want: Option<OpenTy>,
        checked: bool,
    ) -> CaseValues {
        let mut order: Vec<(Needs, usize)> = Vec::new();
        for (place, case) in cases.iter().enumerate() {
            let needs = self.scoped(case.names.clone(), Vec::new(), |elab| elab.needs(case.then));
            order.push((needs, place));
        }
        order.sort_unstable();
        let mut values: Vec<Option<DraftTerm>> = vec![None; cases.len()];
        let mut faults = Vec::new();
        let mut gives: Option<OpenTy> = if checked { want } else { None };
        let mut gives_erred = false;
        for (_, place) in order {
            let (Some(case), Some(slot)) = (cases.get(place), values.get_mut(place)) else {
                continue;
            };
            let want_now = want.map(|ty| self.types.settle(ty));
            let is_known = |ty: &OpenTy| {
                let types = self.types.tables().1;
                types.find_var(*ty, &|_| true).is_none()
            };
            let hint = want_now.filter(is_known).or(gives).or(want_now);
            let value = self.scoped(case.names.clone(), case.facts.clone(), |elab| {
                match (checked, want) {
                    (true, Some(want)) => elab.check(case.then, want),
                    (true, None) | (false, _) => elab.infer(case.then, hint),
                }
            });
            *slot = Some(value);
            if gives.is_some() && checked {
                continue;
            }
            let had = self.ty_of(value);
            let value_erred = self.cause(&[value]).is_some();
            gives = match (gives, value_erred) {
                (None, erred) => {
                    gives_erred = erred;
                    Some(had)
                }
                (Some(gives), true) => Some(gives),
                (Some(_), false) if gives_erred => {
                    gives_erred = false;
                    Some(had)
                }
                (Some(gives), false) => match self.joined(gives, had) {
                    Ok(Some(both)) => Some(both),
                    Ok(None) if want.is_some() => want,
                    Ok(None) => {
                        let (one, other) = (self.types.said(gives), self.types.said(had));
                        let what = fair_base::CitedText::new()
                            .text("the cases give values of one type, and these give a ")
                            .then(&one)
                            .text(" and a ")
                            .then(&other);
                        faults.push(self.fail(
                            error_code!(TypesCode::Mismatch),
                            case.then.at(),
                            what,
                            Vec::new(),
                        ));
                        Some(gives)
                    }
                    Err(why) => {
                        faults.push(self.broken(why, case.then.at(), Vec::new()));
                        Some(gives)
                    }
                },
            };
        }
        CaseValues {
            values: values.into_iter().flatten().collect(),
            gives,
            faults,
        }
    }
}

/// A case once its patterns and its condition are read.
struct CaseRead<'a> {
    then: Node<'a, Expr>,
    pats: Box<[BuiltPat]>,
    when: Option<DraftTerm>,
    /// What the patterns and the condition bind and say, for the case's value.
    names: Vec<PatternBinding>,
    facts: Vec<InferFact>,
}

struct CaseValues {
    values: Vec<DraftTerm>,
    /// No type where there is no case.
    gives: Option<OpenTy>,
    /// Each case whose value is of no one type with those read before it.
    faults: Vec<DraftTerm>,
}

struct Matching<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    at: NodeRef,
    subject: OpenTy,
    left: Option<OpenTy>,
}

impl<'p> PatFold<'p> for Matching<'_, '_, 'p> {
    type Out = Matched;

    fn wild(&mut self) -> Matched {
        let (at, subject) = (self.at, self.subject);
        self.elab
            .matched(Pat::Wild, at, Vec::new(), subject, Leaves::Nothing)
    }

    fn binds(&mut self, name: Node<'p, Name>) -> Matched {
        self.elab.binding(name, self.left.unwrap_or(self.subject))
    }

    fn in_type(&mut self, bind: Option<Node<'p, Name>>, ty: Node<'p, Expr>) -> Matched {
        self.elab.in_type(self.at, bind, ty, self.subject)
    }

    fn named(
        &mut self,
        path: InStore<'p, Path>,
        fields: Option<InStore<'p, FieldPats>>,
    ) -> Matched {
        self.elab.named_pat(self.at, path, fields, self.subject)
    }

    fn in_range(&mut self, range: InStore<'p, NumPat>) -> Matched {
        self.elab.number_pat(self.at, range, self.subject)
    }

    fn text_is(&mut self, text: &'p str) -> Matched {
        let read = {
            let (signed, open) = self.elab.types.tables();
            match open.ty(self.subject).text_read(signed.shapes()) {
                TextRead::FromText { ty, record, field } => Some(Ok((ty, record, field))),
                TextRead::Ambiguous(arms) => Some(Err(arms)),
                TextRead::Text | TextRead::Template(_) => None,
            }
        };
        match read {
            Some(Ok((ty, record, field))) => {
                let term = self
                    .elab
                    .build_from_text(self.at, ty, record, field, text.into());
                if let Some(why) = self.elab.cause(&[term]) {
                    return self.elab.no_pat(why, self.at, self.subject);
                }
                let of = self.elab.ty_of(term);
                let read = (Vec::new(), self.subject, Leaves::Unsaid);
                self.elab.test(
                    self.at,
                    Test::Value(term),
                    (self.subject, of, Compared::Values),
                    read,
                )
            }
            Some(Err(arms)) => {
                let what = self.elab.ambiguous_from_text(&arms);
                self.elab.bad_pat(self.at, what, self.subject)
            }
            None => {
                let of = self.elab.types.open_mut().base(Base::Text);
                self.elab.literal(
                    self.at,
                    Written::Text(text.into()),
                    of,
                    "it is a text",
                    self.subject,
                )
            }
        }
    }

    fn truth_is(&mut self, value: bool) -> Matched {
        let of = self.elab.types.open_mut().base(Base::Bool);
        self.elab.literal(
            self.at,
            Written::Truth(value),
            of,
            "it is a bool",
            self.subject,
        )
    }

    fn none_is(&mut self) -> Matched {
        let (elab, subject) = (&mut *self.elab, self.subject);
        let of = elab.types.open_mut().none();
        let mut made = elab.literal(self.at, Written::None, of, "it is `none`", subject);
        if made.failed.is_none() {
            made.takes = of;
            made.leaves = elab
                .types
                .present(subject)
                .map_or(Leaves::Unsaid, Leaves::Is);
            elab.retake(&made);
        }
        made
    }

    fn any_of(&mut self, pats: Each<'p, SyntaxPat>) -> Matched {
        self.elab.any_of(self.at, pats, self.subject)
    }

    fn list(&mut self, items: Each<'p, SyntaxPat>, rest: Option<InStore<'p, Rest>>) -> Matched {
        self.elab.list_pat(self.at, items, rest, self.subject)
    }

    fn tuple(&mut self, items: Each<'p, SyntaxPat>) -> Matched {
        self.elab.tuple_pat(self.at, items, self.subject)
    }
}

struct FieldRead<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    asked: &'f mut PatternFields,
    node: NodeRef,
    takes: OpenTy,
    found: Option<(FieldId, OpenTy)>,
}

impl FieldRead<'_, '_, '_> {
    fn matched(&mut self, found: FieldId, sub: Matched) {
        self.asked.total &= sub.leaves.total();
        self.asked.failed = self.asked.failed.take().or(sub.failed);
        self.asked.binds.extend(sub.binds);
        self.asked.fields.push((found, sub.id));
    }
}

impl<'a> FieldPatFold<'a> for FieldRead<'_, '_, 'a> {
    type Out = ();

    fn field_is(&mut self, pat: Node<'a, SyntaxPat>) {
        let Some((found, ty)) = self.found else {
            let sub = self.elab.pattern(pat, self.takes);
            self.asked.binds.extend(sub.binds);
            let read = self.elab.draft.build.pat_names(sub.id);
            self.elab.draft.build.settle_loose(read);
            return;
        };
        let is = Named::Names(found.symbol());
        self.asked.names.push((self.node, is));
        let sub = self.elab.pattern(pat, ty);
        self.matched(found, sub);
    }

    fn field_bound(&mut self, name: Node<'a, Name>) {
        if let Some((found, ty)) = self.found {
            let sub = self.elab.binding(name, ty);
            self.matched(found, sub);
        }
    }
}
