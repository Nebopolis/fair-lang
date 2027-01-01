//! The operators. Arithmetic and order are typed by the one number
//! table, equality and the operators of sets by the one relation, and
//! what stands after `∈` is told a type or a collection by the one
//! reader of types.

use fair_base::{Cited, CitedText, Name};
use fair_lang_base::{Reported, error_code};
use fair_names::layout::LaidOut;
use fair_names::scope::{Resolution, Wants};
use fair_names::symbols::Group as _;
use fair_names::symbols::forms::{StatedId, ValueForm};
use fair_syntax::{Expr, InfixFold, InfixOp, Needs, Node, NodeRef, PrefixFold, PrefixOp, Steps};
use fair_terms::{Arith, Arose, AskHow, Domain, Logic, MemberIn, Modal, Ordered, SetMade, Timed};
use fair_types::codes::TypesCode;
use fair_types::fit::compare::{Comparable, Compared};
use fair_types::fit::{Answer, Apart, Fit};
use fair_types::kind::{Base, Chars, Concat, Infer, OpenTy};
use fair_types::num::{NumBase, NumKind, NumType};
use fair_value::Common;

use crate::elab::{Elab, InferFact};
use crate::expr::DraftTerm;

type Number = (DraftTerm, NumKind);
type CommonSides = (DraftTerm, DraftTerm, Common<Infer>, (OpenTy, OpenTy));

impl<'a> Elab<'_, 'a> {
    fn truth(&mut self) -> OpenTy {
        self.types.open_mut().base(Base::Bool)
    }

    pub(super) fn number_of(&mut self, term: DraftTerm) -> Result<(DraftTerm, NumKind), DraftTerm> {
        let at = self.node_of(term);
        if let Some(why) = self.cause(&[term]) {
            return Err(self.broken(why, at, vec![term]));
        }
        let ty = self.ty_of(term);
        match self.types.tables().1.num(ty) {
            NumType::Is(kind) => {
                let plain = self.types.open_mut().number(kind);
                Ok((self.coerce(term, plain), kind))
            }
            NumType::Not => {
                let said = self.types.said(ty);
                let what = CitedText::new()
                    .text("a number is meant here, and this is a ")
                    .then(&said);
                Err(self.fail(error_code!(TypesCode::Mismatch), at, what, vec![term]))
            }
            NumType::Open(_) => {
                let what = "cannot tell the type of this number, write it";
                Err(self.fail(error_code!(TypesCode::Form), at, what, vec![term]))
            }
            NumType::Error(why) => Err(self.broken(why, at, vec![term])),
        }
    }

    pub(super) fn key_of(&mut self, term: DraftTerm) -> DraftTerm {
        let ty = self.ty_of(term);
        if self.types.tables().1.ty(ty).unrefined().orders_as_key() {
            return term;
        }
        match self.number_of(term) {
            Ok((of, _)) => of,
            Err(failed) => failed,
        }
    }

    fn some_number(&mut self, term: DraftTerm) -> Option<NumKind> {
        let ty = self.ty_of(term);
        let held = self.types.present(ty)?;
        match self.types.tables().1.num(held) {
            NumType::Is(kind) => Some(kind),
            NumType::Not | NumType::Open(_) | NumType::Error(_) => None,
        }
    }

    fn numbers(
        &mut self,
        at: NodeRef,
        left: DraftTerm,
        right: DraftTerm,
    ) -> Result<(Number, Number), DraftTerm> {
        match (self.number_of(left), self.number_of(right)) {
            (Ok(left), Ok(right)) => Ok((left, right)),
            (Err(failed), Ok((other, _))) | (Ok((other, _)), Err(failed)) => {
                let why = self.cause(&[failed]);
                Err(match why {
                    Some(why) => self.broken(why, at, vec![failed, other]),
                    None => failed,
                })
            }
            (Err(left), Err(right)) => {
                let why = self.cause(&[left]);
                Err(match why {
                    Some(why) => self.broken(why, at, vec![left, right]),
                    None => left,
                })
            }
        }
    }

    pub(super) fn prefix(&mut self, at: NodeRef, op: PrefixOp, of: Node<'a, Expr>) -> DraftTerm {
        op.fold(&mut Operated {
            elab: self,
            at,
            sides: of,
            hint: None,
        })
    }

    pub(super) fn within(
        &mut self,
        at: NodeRef,
        bound: Node<'a, Expr>,
        of: Node<'a, Expr>,
    ) -> DraftTerm {
        let span = self.types.open_mut().base(Base::Num(NumBase::Duration));
        let truth = self.truth();
        let (bound, of) = (self.check(bound, span), self.check(of, truth));
        self.lower_temporal_within(bound, of, truth, at)
    }

    pub(super) fn infix(
        &mut self,
        at: NodeRef,
        left: Node<'a, Expr>,
        op: InfixOp,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        op.fold(&mut Operated {
            elab: self,
            at,
            sides: (left, right),
            hint,
        })
    }

    /// What `expr` has to be told by what stands beside it.
    pub(super) fn needs(&mut self, expr: Node<'a, Expr>) -> Needs {
        expr.needs(&mut |path| self.path_needs(path))
    }

    /// A variant's name alone needs the enum that is asked. The name of a record's
    /// declared value, or of what has no value, needs to be told whether it is the
    /// name that is meant.
    pub(super) fn path_needs(&mut self, mut path: Steps<'a>) -> Needs {
        let Some((_, head)) = path.next() else {
            return Needs::NOTHING;
        };
        if self.local_named(head).is_some() {
            return Needs::NOTHING;
        }
        let tail: Vec<&Name> = path.map(|(_, name)| name).collect();
        let names = self.types.tables().0.names();
        match names.resolve(self.draft.scope, head, &tail, Wants::Any) {
            Resolution::Is(found) => match ValueForm::of(found) {
                Some(ValueForm::Variant(_)) if tail.is_empty() => Needs::TYPE,
                Some(ValueForm::Stated(StatedId::Const(_) | StatedId::Value(_)))
                    if self.named_record(found).is_some() =>
                {
                    Needs::NAME
                }
                Some(_) => Needs::NOTHING,
                None => Needs::NAME,
            },
            Resolution::Missed(_) if tail.is_empty() => Needs::TYPE,
            Resolution::Missed(_) | Resolution::Later => Needs::NOTHING,
        }
    }

    fn sides(
        &mut self,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> (DraftTerm, DraftTerm) {
        if self.needs(left) > self.needs(right) {
            let right = self.infer(right, hint);
            let asked = self.ty_of(right);
            (self.infer(left, Some(asked)), right)
        } else {
            let left = self.infer(left, hint);
            let asked = self.ty_of(left);
            (left, self.infer(right, Some(asked)))
        }
    }

    fn common(
        &mut self,
        at: NodeRef,
        left: DraftTerm,
        right: DraftTerm,
    ) -> Result<CommonSides, DraftTerm> {
        if let Some(why) = self.cause(&[left, right]) {
            return Err(self.broken(why, at, vec![left, right]));
        }
        let (have, other) = (
            self.ty_of(self.declared(left)),
            self.ty_of(self.declared(right)),
        );
        let never = "so the two are never equal";
        let here = self.node_of(right);
        let side = |elab: &mut Self, ty: OpenTy| {
            let ty = elab.peel(ty);
            let kind = elab.types.tables().1.ty(ty);
            (kind.names_a_node(), kind.laid_out_by().is_some())
        };
        let ((named, record), (other_named, other_record)) = (side(self, have), side(self, other));
        if (named && other_record) || (record && other_named) {
            let (had, asked) = (self.types.said(have), self.types.said(other));
            let what = CitedText::new()
                .text("a ")
                .then(&had)
                .text(" and a ")
                .then(&asked)
                .text(
                    " are not compared: a name of a declared value equals another name by its \
                     node, so compare one of its fields",
                );
            return Err(self.fail(
                error_code!(TypesCode::Mismatch),
                here,
                what,
                vec![left, right],
            ));
        }
        let joined = self.shared((at, here), have, other, &[left, right], never)?;
        let (left, right) = (self.coerce(left, joined), self.coerce(right, joined));
        Ok((left, right, self.common_at(joined), (have, other)))
    }

    fn comparable(
        &mut self,
        (have, other): (OpenTy, OpenTy),
        at: OpenTy,
        compared: Compared,
    ) -> Result<Comparable, CitedText<Cited>> {
        self.types.comparable((have, other), at, compared)
    }

    fn allowed(
        &mut self,
        node: NodeRef,
        sides: (OpenTy, OpenTy),
        at: OpenTy,
        compared: Compared,
        parts: &[DraftTerm],
    ) -> Result<Comparable, DraftTerm> {
        self.comparable(sides, at, compared).map_err(|what| {
            let code = error_code!(TypesCode::Interface);
            self.fail(code, node, what, parts.to_vec())
        })
    }

    pub(super) fn matchable(
        &mut self,
        node: NodeRef,
        subject: OpenTy,
        of: OpenTy,
        compared: Compared,
    ) -> Result<Comparable, Reported> {
        let at = self.types.trial(|mut types| {
            let at = types
                .join(subject, of)
                .found()
                .map(|at| at.map(|at| types.settle(at)));
            (at, fair_types::Trial::Discard)
        })?;
        self.comparable((subject, of), at.unwrap_or(subject), compared)
            .map_err(|what| {
                let span = self.types.tables().0.names().files().span(node);
                Reported::new(error_code!(TypesCode::Interface), span, what.into())
            })
    }

    fn shared(
        &mut self,
        at: (NodeRef, NodeRef),
        have: OpenTy,
        other: OpenTy,
        parts: &[DraftTerm],
        never: &str,
    ) -> Result<OpenTy, DraftTerm> {
        let unknown = |elab: &mut Self| {
            let what = "cannot tell the type the two are compared at, write it";
            elab.fail(error_code!(TypesCode::Form), at.0, what, parts.to_vec())
        };
        match self.types.join(have, other) {
            Answer::Yes(joined) => Ok(self.types.settle(joined)),
            Answer::Error(why) => Err(self.broken(why, at.0, parts.to_vec())),
            Answer::Open(_) => Err(unknown(self)),
            Answer::No(_) => match self.types.apart(have, other) {
                Apart::Disjoint => {
                    let (had, asked) = (self.types.said(have), self.types.said(other));
                    let what = CitedText::new()
                        .text("a ")
                        .then(&had)
                        .text(" and a ")
                        .then(&asked)
                        .text(" share no value, ")
                        .text(never);
                    Err(self.fail(error_code!(TypesCode::Mismatch), at.1, what, parts.to_vec()))
                }
                Apart::Meet => {
                    let (had, asked) = (self.types.said(have), self.types.said(other));
                    let what = CitedText::new()
                        .text("a ")
                        .then(&had)
                        .text(" and a ")
                        .then(&asked)
                        .text(
                            " are compared as values of one type, and no type holds both: say \
                             which type is meant",
                        );
                    Err(self.fail(error_code!(TypesCode::Mismatch), at.0, what, parts.to_vec()))
                }
                Apart::Open(_) => Err(unknown(self)),
                Apart::Error(why) => Err(self.broken(why, at.0, parts.to_vec())),
            },
        }
    }

    fn common_at(&mut self, joined: OpenTy) -> Common<Infer> {
        let record = self.types.peel_refined(joined);
        let fields = if let Some(record) = self.types.tables().1.ty(record).laid_out_by() {
            let laid = LaidOut::found(self.types.tables().0.names().layouts(), record);
            let laid = laid.and_then(|laid| laid.as_ref().ok());
            laid.map(|laid| laid.members().iter().map(|member| member.member).collect())
        } else {
            None
        };
        match fields {
            Some(fields) => Common::Fields { at: joined, fields },
            None => Common::At(joined),
        }
    }

    pub(super) fn writes(&mut self, then: DraftTerm, facts: &[InferFact]) {
        let stated = self.draft.build.term_ref(then).conjuncts();
        for one in &stated {
            let Some((left, right)) = self.draft.build.term_ref(*one).equated() else {
                continue;
            };
            let others = stated.iter().filter(|other| *other != one);
            let mut around = facts.to_vec();
            around.extend(others.map(|other| InferFact::Holds(*other)));
            self.scoped(Vec::new(), around, |elab| {
                elab.written(left, right);
                elab.written(right, left);
            });
        }
    }

    fn written(&mut self, after: DraftTerm, value: DraftTerm) {
        let bare_after = self.bare(after);
        if !self.draft.build.term_ref(bare_after).reads_after() {
            return;
        }
        let (have, want) = (self.ty_of(value), self.ty_of(bare_after));
        match self.types.fit(have, want) {
            Fit::Owed(how) => {
                let owed = AskHow::Read {
                    have,
                    how: how.asked(),
                };
                self.asked_by(Arose::Write, |elab| elab.owes(value, want, owed));
            }
            Fit::Fits(_) | Fit::No(_) | Fit::Open(_) | Fit::Error(_) => {}
        }
    }

    fn compare(
        &mut self,
        at: NodeRef,
        negated: bool,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
    ) -> DraftTerm {
        let sides = self.sides(left, right, None);
        self.compared(at, negated, sides)
    }

    /// Notes that `stated`, the comparison written at `at`, says what a call leaves or gives,
    /// or fails where no rule may say it there.
    fn becomes(&mut self, at: NodeRef, stated: DraftTerm) -> DraftTerm {
        if self.cause(&[stated]).is_some() {
            return stated;
        }
        let what = match &self.draft.outcomes {
            None => {
                "`:=` and `:∈` say what a call or a start leaves or gives: write one in the `then` \
                 of a rule under an effect, on an op, or on a lifespan end, and compare with `=` \
                 anywhere else"
            }
            Some(places) if !places.contains(&at) => {
                "what a call leaves or gives is said by the whole of a `then`, by a side of `∧`, \
                 right of `⇒` or by a `match` arm, where one reading of it holds: compare with \
                 `=` here"
            }
            Some(_) => {
                let of = self.draft.build.term_ref(stated).stated_of();
                match of {
                    Some((of, None)) if self.draft.build.term_ref(of).is_left_by_call() => {
                        self.draft.build.states(self.bare(stated));
                        return stated;
                    }
                    Some((of, Some(ty))) if self.draft.build.term_ref(of).is_left_by_call() => {
                        self.draft.becomes_any.push((self.bare(stated), at, ty));
                        return stated;
                    }
                    Some(_) => {
                        "the left of `:=` and `:∈` is what the call leaves or gives: a primed \
                         place, `result`, `answer`, or what a function reads of a primed place"
                    }
                    None => "the right of `:∈` is a type, each value of which is right",
                }
            }
        };
        self.fail(error_code!(TypesCode::Form), at, what, vec![stated])
    }

    /// That `left` and `right` are one value, or where `negated`, that they are not.
    pub(super) fn compared(
        &mut self,
        at: NodeRef,
        negated: bool,
        (left, right): (DraftTerm, DraftTerm),
    ) -> DraftTerm {
        let truth = self.truth();
        let (left, right, common, sides) = match self.common(at, left, right) {
            Ok(common) => common,
            Err(failed) => return failed,
        };
        let joined = common.ty();
        match self.allowed(at, sides, joined, Compared::Values, &[left, right]) {
            Ok(plain) => self.lower_compare(negated, (common, plain), (left, right), truth, at),
            Err(failed) => failed,
        }
    }

    fn order(
        &mut self,
        at: NodeRef,
        op: Ordered,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
    ) -> DraftTerm {
        let (left, right) = (self.infer(left, None), self.infer(right, None));
        let (left_some, right_some) = (self.some_number(left), self.some_number(right));
        let numbers = if left_some.is_none() && right_some.is_none() {
            self.numbers(at, left, right)
        } else {
            let mut side = |term: DraftTerm, some: Option<NumKind>| match some {
                Some(kind) => Ok((term, kind)),
                None => self.number_of(term),
            };
            side(left, left_some).and_then(|left| Ok((left, side(right, right_some)?)))
        };
        let ((left, had), (right, other)) = match numbers {
            Ok(numbers) => numbers,
            Err(failed) => return failed,
        };
        match had.order(other) {
            Ok(kind) => {
                let (ty, truth) = (self.types.open_mut().number(kind), self.truth());
                let some = self.types.open_mut().optional(ty);
                let side_ty =
                    |optional: Option<NumKind>| if optional.is_some() { some } else { ty };
                let left = self.coerce(left, side_ty(left_some));
                let right = self.coerce(right, side_ty(right_some));
                self.lower_order(op, kind, left, right, truth, at)
            }
            Err(why) => {
                let symbols = self.types.tables().0.names().symbols();
                let (had, other) = (had.said(symbols), other.said(symbols));
                let what = CitedText::new()
                    .text("a ")
                    .then(&had)
                    .text(" and a ")
                    .then(&other)
                    .text(" have no order between them: ")
                    .then(&why.said());
                self.fail(
                    error_code!(TypesCode::Mismatch),
                    at,
                    what,
                    vec![left, right],
                )
            }
        }
    }

    fn arith(
        &mut self,
        at: NodeRef,
        op: Arith,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
    ) -> DraftTerm {
        let sides = (self.infer(left, None), self.infer(right, None));
        self.reckoned(at, op, sides)
    }

    /// What `op` makes of the numbers `left` and `right`.
    pub(super) fn reckoned(
        &mut self,
        at: NodeRef,
        op: Arith,
        (left, right): (DraftTerm, DraftTerm),
    ) -> DraftTerm {
        let ((left, had), (right, other)) = match self.numbers(at, left, right) {
            Ok(numbers) => numbers,
            Err(failed) => return failed,
        };
        match op.rule(had, other) {
            Ok(rule) => {
                let ty = self.types.open_mut().number(rule.gives);
                self.lower_arith(op, rule, left, right, ty, at)
            }
            Err(why) => {
                let symbols = self.types.tables().0.names().symbols();
                let (had, other) = (had.said(symbols), other.said(symbols));
                let span = self.files.span(at);
                let what = CitedText::new()
                    .text("`")
                    .text(&op.to_string())
                    .text("` has no rule for a ")
                    .then(&had)
                    .text(" and a ")
                    .then(&other)
                    .text(": ")
                    .then(&why.said());
                let why = Reported::new(error_code!(TypesCode::Mismatch), span, what.into());
                self.broken(why, at, vec![left, right])
            }
        }
    }

    fn range(&mut self, at: NodeRef, low: Node<'a, Expr>, high: Node<'a, Expr>) -> DraftTerm {
        let (low, high) = (self.infer(low, None), self.infer(high, None));
        match self.whole_ends(at, low, high) {
            Ok((low, high)) => {
                let of = self.types.open_mut().base(Base::Num(NumBase::Int));
                let ty = self.types.open_mut().set(of);
                self.lower_range(low, high, ty, at)
            }
            Err(failed) => failed,
        }
    }

    fn whole_ends(
        &mut self,
        at: NodeRef,
        low: DraftTerm,
        high: DraftTerm,
    ) -> Result<(DraftTerm, DraftTerm), DraftTerm> {
        let (low, high, kind) = self.ends(at, low, high)?;
        if kind.whole() {
            return Ok((low, high));
        }
        let said = kind.said(self.types.tables().0.names().symbols());
        let what = CitedText::new()
            .text("a range that is a set runs between whole numbers, and this one is of ")
            .then(&said)
            .text(", which has no members to list: test a value with `x ∈ a .. b`");
        Err(self.fail(error_code!(TypesCode::Mismatch), at, what, vec![low, high]))
    }

    pub(super) fn ends(
        &mut self,
        at: NodeRef,
        low: DraftTerm,
        high: DraftTerm,
    ) -> Result<(DraftTerm, DraftTerm, NumKind), DraftTerm> {
        let ((low, had), (high, other)) = self.numbers(at, low, high)?;
        match had.order(other) {
            Ok(kind) => {
                let ty = self.types.open_mut().number(kind);
                Ok((self.coerce(low, ty), self.coerce(high, ty), kind))
            }
            Err(why) => {
                let symbols = self.types.tables().0.names().symbols();
                let (had, other) = (had.said(symbols), other.said(symbols));
                let what = CitedText::new()
                    .text("a range runs between two numbers of one kind, and these are a ")
                    .then(&had)
                    .text(" and a ")
                    .then(&other)
                    .text(": ")
                    .then(&why.said());
                Err(self.fail(error_code!(TypesCode::Mismatch), at, what, vec![low, high]))
            }
        }
    }

    fn sets(
        &mut self,
        at: NodeRef,
        op: Option<SetMade>,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let (left, right) = self.sides(left, right, hint);
        if let Some(why) = self.cause(&[left, right]) {
            return self.broken(why, at, vec![left, right]);
        }
        for side in [left, right] {
            let ty = self.ty_of(side);
            let inner = self.types.peel_refined(ty);
            let kind = self.types.tables().1.ty(inner);
            let set = kind.element().is_some_and(|(kind, _)| kind.is_set());
            if !set && self.types.tables().1.var_of(inner).is_none() {
                let said = self.types.said(ty);
                let what = CitedText::new()
                    .text("a set is meant here, and this is a ")
                    .then(&said);
                let at = self.node_of(side);
                return self.fail(
                    error_code!(TypesCode::Mismatch),
                    at,
                    what,
                    vec![left, right],
                );
            }
        }
        let (left, right, common) = match self.common(at, left, right) {
            Ok((left, right, common, _)) => (left, right, common.ty()),
            Err(failed) => return failed,
        };
        if let Some(op) = op {
            let made = self.made_of(common);
            self.lower_set_op(op, left, right, made, at)
        } else {
            let truth = self.truth();
            self.lower_subset(left, right, truth, at)
        }
    }

    fn concat(
        &mut self,
        at: NodeRef,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        if self.needs(left).is_of_name() {
            let (left, right) = self.sides(left, right, hint);
            let ty = self.ty_of(left);
            let inner = self.types.peel_refined(ty);
            let joins = self.types.tables().1.ty(inner).concat();
            return match (self.cause(&[left]), joins) {
                (Some(_), _) | (None, Some(Concat::List)) => self.concat_lists(at, left, right),
                (None, _) => self.no_concat(left, right),
            };
        }
        let left = self.infer(left, hint);
        if let Some(why) = self.cause(&[left]) {
            let right = self.infer(right, None);
            return self.broken(why, at, vec![left, right]);
        }
        let ty = self.ty_of(left);
        let inner = self.types.peel_refined(ty);
        let (text, path) = (
            self.types.open_mut().base(Base::Chars(Chars::Text)),
            self.types.open_mut().base(Base::Chars(Chars::Path)),
        );
        let joins = self.types.tables().1.ty(inner).concat();
        match joins {
            Some(Concat::Text) => {
                let (left, right) = (self.coerce(left, text), self.check(right, text));
                self.lower_concat(left, right, text, at)
            }
            Some(Concat::Path) => {
                let left = self.coerce(left, path);
                let right = self.infer(right, None);
                let had = self.ty_of(right);
                let as_path = self.types.within(had, path);
                let right = self.coerce(right, if as_path { path } else { text });
                self.lower_concat(left, right, path, at)
            }
            Some(Concat::List) => {
                let right = self.infer(right, Some(ty));
                self.concat_lists(at, left, right)
            }
            Some(Concat::Template) => {
                let asked = hint.map(|hint| self.types.peel_refined(hint));
                let asked =
                    asked.filter(|asked| self.types.tables().1.ty(*asked).joins_templates());
                let whole = asked.unwrap_or(inner);
                let (left, right) = (self.coerce(left, whole), self.check(right, whole));
                self.lower_concat(left, right, whole, at)
            }
            None => {
                let right = self.infer(right, None);
                self.no_concat(left, right)
            }
        }
    }

    fn concat_lists(&mut self, at: NodeRef, left: DraftTerm, right: DraftTerm) -> DraftTerm {
        match self.common(at, left, right) {
            Ok((left, right, common, _)) => {
                let made = self.made_of(common.ty());
                self.lower_concat(left, right, made, at)
            }
            Err(failed) => failed,
        }
    }

    /// The type of the collection an operator makes of two of `common`: a
    /// condition that both meet may not hold of it.
    fn made_of(&mut self, common: OpenTy) -> OpenTy {
        self.types.peel_refined(common)
    }

    fn no_concat(&mut self, left: DraftTerm, right: DraftTerm) -> DraftTerm {
        let ty = self.ty_of(left);
        let said = self.types.said(ty);
        let what = CitedText::new()
            .text("`++` joins two texts, two lists, or a path and a text, and this is a ")
            .then(&said);
        let at = self.node_of(left);
        self.fail(
            error_code!(TypesCode::Mismatch),
            at,
            what,
            vec![left, right],
        )
    }

    fn member_of(
        &mut self,
        at: NodeRef,
        negated: bool,
        elem: Node<'a, Expr>,
        of: Node<'a, Expr>,
    ) -> DraftTerm {
        let (elem, read) = self.domain(of, elem);
        let (of, member, _) = match read {
            Ok(read) => read,
            Err(failed) => return self.rests(at, failed, vec![elem, failed]),
        };
        match of {
            Domain::Collection(held) => self.in_held(at, negated, elem, held, member),
            Domain::Type(ty) => self.in_typed(at, negated, elem, ty),
            Domain::Range(range) => {
                let ends = (range.low, range.high, range.at);
                self.in_range(at, negated, elem, ends)
            }
        }
    }

    fn rests(&mut self, at: NodeRef, failed: DraftTerm, parts: Vec<DraftTerm>) -> DraftTerm {
        let why = self.cause(&[failed]);
        why.map_or(failed, |why| self.broken(why, at, parts))
    }

    fn in_range(
        &mut self,
        at: NodeRef,
        negated: bool,
        elem: DraftTerm,
        (low, high, kind): (DraftTerm, DraftTerm, NumKind),
    ) -> DraftTerm {
        let truth = self.truth();
        let (elem, had) = match self.number_of(elem) {
            Ok(number) => number,
            Err(failed) => return self.rests(at, failed, vec![failed, low, high]),
        };
        match had.order(kind) {
            Ok(kind) => {
                let ty = self.types.open_mut().number(kind);
                let elem = self.coerce(elem, ty);
                let (low, high) = (self.coerce(low, ty), self.coerce(high, ty));
                self.lower_member(
                    negated,
                    elem,
                    MemberIn::Range(fair_terms::RangeOf {
                        low,
                        high,
                        at: kind,
                    }),
                    Common::At(ty),
                    &[elem, low, high],
                    (truth, at),
                )
            }
            Err(why) => {
                let symbols = self.types.tables().0.names().symbols();
                let (had, kind) = (had.said(symbols), kind.said(symbols));
                let what = CitedText::new()
                    .text("a ")
                    .then(&had)
                    .text(" is never in a range of ")
                    .then(&kind)
                    .text(": ")
                    .then(&why.said());
                self.fail(
                    error_code!(TypesCode::Mismatch),
                    at,
                    what,
                    vec![elem, low, high],
                )
            }
        }
    }

    fn in_typed(&mut self, at: NodeRef, negated: bool, elem: DraftTerm, ty: OpenTy) -> DraftTerm {
        let truth = self.truth();
        if let Some(why) = self.cause(&[elem]) {
            return self.broken(why, at, vec![elem]);
        }
        let had = self.ty_of(elem);
        let never = "so the one is never of the other";
        let whole = match self.shared((at, at), had, ty, &[elem], never) {
            Ok(whole) => whole,
            Err(failed) => return failed,
        };
        let plain = match self.allowed(at, (had, ty), whole, Compared::Type, &[elem]) {
            Ok(plain) => plain,
            Err(failed) => return failed,
        };
        let elem = self.coerce(elem, whole);
        match self.types.fit(ty, whole) {
            Fit::Fits(_) => self.lower_member(
                negated,
                elem,
                MemberIn::Type(ty, plain),
                Common::At(whole),
                &[elem],
                (truth, at),
            ),
            Fit::Owed(_) | Fit::No(_) | Fit::Open(_) => {
                let what = "cannot tell the type the two are compared at, write it";
                self.fail(error_code!(TypesCode::Form), at, what, vec![elem])
            }
            Fit::Error(why) => self.broken(why, at, vec![elem]),
        }
    }

    fn in_held(
        &mut self,
        at: NodeRef,
        negated: bool,
        elem: DraftTerm,
        held: DraftTerm,
        member: OpenTy,
    ) -> DraftTerm {
        let truth = self.truth();
        if let Some(why) = self.cause(&[elem]) {
            return self.broken(why, at, vec![elem, held]);
        }
        let had = self.ty_of(elem);
        let never = "so the one is never among the others";
        let joined = match self.shared((at, at), had, member, &[elem, held], never) {
            Ok(joined) => joined,
            Err(failed) => return failed,
        };
        let plain = match self.allowed(at, (had, member), joined, Compared::Values, &[elem, held]) {
            Ok(plain) => plain,
            Err(failed) => return failed,
        };
        let inner = self.ty_of(held);
        let inner = self.types.peel_refined(inner);
        let all =
            if (self.types.tables().1.ty(inner).element()).is_some_and(|(kind, _)| kind.is_set()) {
                self.types.open_mut().set(joined)
            } else {
                self.types.open_mut().list(joined)
            };
        let (elem, held) = (self.coerce(elem, joined), self.coerce(held, all));
        let common = self.common_at(joined);
        self.lower_member(
            negated,
            elem,
            MemberIn::Collection(held, plain),
            common,
            &[elem, held],
            (truth, at),
        )
    }
}

struct Operated<'o, 'e, 'a, S> {
    elab: &'o mut Elab<'e, 'a>,
    at: NodeRef,
    sides: S,
    hint: Option<OpenTy>,
}

type Prefixed<'o, 'e, 'a> = Operated<'o, 'e, 'a, Node<'a, Expr>>;
type Infixed<'o, 'e, 'a> = Operated<'o, 'e, 'a, (Node<'a, Expr>, Node<'a, Expr>)>;

impl Prefixed<'_, '_, '_> {
    fn modal(&mut self, op: Modal) -> DraftTerm {
        let truth = self.elab.truth();
        let of = self.elab.check(self.sides, truth);
        self.elab.lower_temporal_modal(op, of, truth, self.at)
    }
}

impl PrefixFold for Prefixed<'_, '_, '_> {
    type Out = DraftTerm;

    fn not(&mut self) -> DraftTerm {
        let truth = self.elab.truth();
        let of = self.elab.check(self.sides, truth);
        self.elab.lower_not(of, truth, self.at)
    }

    fn always(&mut self) -> DraftTerm {
        self.modal(Modal::Always)
    }

    fn eventually(&mut self) -> DraftTerm {
        self.modal(Modal::Eventually)
    }

    fn once(&mut self) -> DraftTerm {
        self.modal(Modal::Once)
    }

    fn neg(&mut self) -> DraftTerm {
        let (elab, at) = (&mut *self.elab, self.at);
        let of = elab.infer(self.sides, None);
        let (of, kind) = match elab.number_of(of) {
            Ok(number) => number,
            Err(failed) => return failed,
        };
        match kind.neg() {
            Ok(gives) => {
                let ty = elab.types.open_mut().number(gives);
                elab.lower_neg(kind, of, ty, at)
            }
            Err(why) => {
                let said = kind.said(elab.types.tables().0.names().symbols());
                let what = CitedText::new()
                    .text("`-` takes no ")
                    .then(&said)
                    .text(": ")
                    .then(&why.said());
                elab.fail(error_code!(TypesCode::Mismatch), at, what, vec![of])
            }
        }
    }
}

impl Infixed<'_, '_, '_> {
    fn logic(&mut self, op: Logic) -> DraftTerm {
        let (elab, at, (left, right)) = (&mut *self.elab, self.at, self.sides);
        let truth = elab.truth();
        let (left, bound) = elab.tested(|elab| elab.check(left, truth));
        let (names, facts) = match op.left_known() {
            Some(true) => (bound, elab.learn(left, true)),
            Some(false) => (Vec::new(), elab.learn(left, false)),
            None => (Vec::new(), Vec::new()),
        };
        let right = elab.scoped(names, facts, |elab| elab.check(right, truth));
        elab.lower_logic(op, left, right, truth, at)
    }

    fn timed(&mut self, op: Timed) -> DraftTerm {
        let (elab, (left, right)) = (&mut *self.elab, self.sides);
        let truth = elab.truth();
        let (left, right) = (elab.check(left, truth), elab.check(right, truth));
        elab.lower_temporal_timed(op, left, right, truth, self.at)
    }

    fn equal(&mut self, negated: bool) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.compare(self.at, negated, left, right)
    }

    fn ordered(&mut self, op: Ordered) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.order(self.at, op, left, right)
    }

    fn within(&mut self, negated: bool) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.member_of(self.at, negated, left, right)
    }

    fn arithmetic(&mut self, op: Arith) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.arith(self.at, op, left, right)
    }

    fn made(&mut self, op: SetMade) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.sets(self.at, Some(op), left, right, self.hint)
    }
}

impl InfixFold for Infixed<'_, '_, '_> {
    type Out = DraftTerm;

    fn and(&mut self) -> DraftTerm {
        self.logic(Logic::And)
    }

    fn or(&mut self) -> DraftTerm {
        self.logic(Logic::Or)
    }

    fn implies(&mut self) -> DraftTerm {
        self.logic(Logic::Implies)
    }

    fn iff(&mut self) -> DraftTerm {
        self.logic(Logic::Iff)
    }

    fn before(&mut self) -> DraftTerm {
        self.timed(Timed::Before)
    }

    fn until(&mut self) -> DraftTerm {
        self.timed(Timed::Until)
    }

    fn eq(&mut self) -> DraftTerm {
        self.equal(false)
    }

    fn ne(&mut self) -> DraftTerm {
        self.equal(true)
    }

    fn becomes(&mut self) -> DraftTerm {
        let stated = self.equal(false);
        self.elab.becomes(self.at, stated)
    }

    fn becomes_in(&mut self) -> DraftTerm {
        let stated = self.within(false);
        self.elab.becomes(self.at, stated)
    }

    fn lt(&mut self) -> DraftTerm {
        self.ordered(Ordered::Less)
    }

    fn le(&mut self) -> DraftTerm {
        self.ordered(Ordered::AtMost)
    }

    fn gt(&mut self) -> DraftTerm {
        self.ordered(Ordered::Greater)
    }

    fn ge(&mut self) -> DraftTerm {
        self.ordered(Ordered::AtLeast)
    }

    fn in_(&mut self) -> DraftTerm {
        self.within(false)
    }

    fn not_in(&mut self) -> DraftTerm {
        self.within(true)
    }

    fn subset(&mut self) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.sets(self.at, None, left, right, None)
    }

    fn range(&mut self) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.range(self.at, left, right)
    }

    fn add(&mut self) -> DraftTerm {
        self.arithmetic(Arith::Add)
    }

    fn sub(&mut self) -> DraftTerm {
        self.arithmetic(Arith::Sub)
    }

    fn mul(&mut self) -> DraftTerm {
        self.arithmetic(Arith::Mul)
    }

    fn div(&mut self) -> DraftTerm {
        self.arithmetic(Arith::Div)
    }

    fn union(&mut self) -> DraftTerm {
        self.made(SetMade::Union)
    }

    fn inter(&mut self) -> DraftTerm {
        self.made(SetMade::Inter)
    }

    fn without(&mut self) -> DraftTerm {
        self.made(SetMade::Without)
    }

    fn concat(&mut self) -> DraftTerm {
        let (left, right) = self.sides;
        self.elab.concat(self.at, left, right, self.hint)
    }
}
