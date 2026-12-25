//! The folds another crate reads a file's forms through, and the facts its
//! handles answer. Each fold has one method per form at its position, and
//! the handle's `fold` is the one match that picks it: a reader implements
//! the fold once, at its one crossing, and builds its own values there.

use std::fmt;

use fair_base::{Decimal, Name};
use fair_lang_base::{Id, Reported};

use crate::expression::{
    Bounding, Built, CollectionKind, Construct, Expr, ExprKind, ExtremeBy, Extremum, HoleBound,
    Item, ItemIs, Key, MapEntry, Quant, Ranged, ValueExpr, ValueHole, Valued,
};
use crate::forms::seal::{HeadOf, Named};
use crate::forms::{
    AliasHead, AliasOf, AnswerDecl, AnswerFrame, AnswerHead, Answered, Attr, BodyLine, BoundExpr,
    BoundTo, ComponentChild, ComponentDecl, ComponentLine, ConstDecl, ConstHead, Decl, DeclIs,
    DoCall, EffectDecl, EffectHead, EnumChild, EnumDecl, EnumHead, EnumLine, FieldDecl, FlowDecl,
    FlowHead, FnDecl, ForEach, Free, Gives, Goal, GoesTo, Grade, Headed, InterfaceChild,
    InterfaceDecl, InterfaceHead, InterfaceLine, Invoke, MachineChild, MachineDecl, MachineHead,
    MachineLine, MethodBoundIs, MethodDecl, MethodHead, MethodParam, NamedForm, OpDecl, OpGives,
    OpHead, OpInput, OpResult, Otherwise, Owned, Owns, PartIs, PartLine, ProvidesChild,
    ProvidesDecl, ProvidesHead, ProvidesLine, RecordDecl, RecordHead, RecordSlot, RuleDecl,
    RuleHead, SectionDecl, Signature, SlotLine, Slots, Stated, Step, SubsetDecl, SubsetHead,
    Target, Top, TopLine, Transition, TransitionHead, TypeChild, TypeLine, TypeParamDecl,
    TypedName, UnitDecl, UnitHead, UseDecl, ValueDecl, ValueHead, VarDecl, VariantDecl,
};
use crate::handle::{Each, InStore, InlineParts, Node, ReadLines, Steps};
use crate::member::{Member, Path};
use crate::ops::{Between, InfixOp, PrefixOp};
use crate::pattern::{
    Case, FieldPat, FieldPatIs, FieldPats, NumPat, Pat, PatIs, Rest, RestIs, Signed,
};
use crate::store::{NodeRef, Store, Stored};
use crate::text::{TextNode, TextOf};
use crate::token::Num;
use crate::tree::{Forks, NodeId, Unnoted as _};

// Expressions.

/// What a reader makes of an expression, one method per form. A type is
/// read through [`TypeFold`] instead.
pub trait ExprFold<'p> {
    /// What the reader makes.
    type Out;

    /// A name.
    fn name(&mut self, name: Node<'p, Name>) -> Self::Out;
    /// `none`.
    fn none(&mut self) -> Self::Out;
    /// `true` or `false`.
    fn truth(&mut self, value: bool) -> Self::Out;
    /// A number, with the unit written against it.
    fn number(&mut self, value: Num, unit: Option<Node<'p, Name>>) -> Self::Out;
    /// A text, with its holes.
    fn text(&mut self, text: InStore<'p, TextNode>) -> Self::Out;
    /// `[a, b]` or `{a, b}`.
    fn collection(&mut self, kind: CollectionKind, items: Each<'p, Expr>) -> Self::Out;
    /// `{ k: v, ... }`: a non-empty map literal.
    fn map(&mut self, entries: InlineParts<'p, MapEntry>) -> Self::Out;
    /// `(a, b, ...)`: a tuple literal of two or more elements.
    fn tuple(&mut self, items: Each<'p, Expr>) -> Self::Out;
    /// `x.f`: `whole` is the expression, `of` what the member is read of.
    fn field(
        &mut self,
        whole: Node<'p, Expr>,
        of: Node<'p, Expr>,
        member: Node<'p, Member>,
    ) -> Self::Out;
    /// `t.0`: positional tuple element read.
    fn tuple_index(&mut self, of: Node<'p, Expr>, index: usize) -> Self::Out;
    /// `x'`.
    fn prime(&mut self, of: Node<'p, Expr>) -> Self::Out;
    /// A refinement, an optional or type arguments, written where a value
    /// stands.
    fn type_written(&mut self, written: TypeInValue<'p>) -> Self::Out;
    /// `f(a, b)`.
    fn call(&mut self, callee: Node<'p, Expr>, args: Each<'p, Expr>) -> Self::Out;
    /// `_ { f = v }`: the record asked where the value stands.
    fn build_asked(&mut self, items: InlineParts<'p, Item>) -> Self::Out;
    /// `r { f = v }`.
    fn build_of(&mut self, head: Node<'p, Expr>, items: InlineParts<'p, Item>) -> Self::Out;
    /// A prefix operator and its operand.
    fn prefix(&mut self, op: PrefixOp, of: Node<'p, Expr>) -> Self::Out;
    /// An infix operator between its operands.
    fn infix(&mut self, left: Node<'p, Expr>, op: InfixOp, right: Node<'p, Expr>) -> Self::Out;
    /// `◇≤ d · P`.
    fn within(&mut self, bound: Node<'p, Expr>, of: Node<'p, Expr>) -> Self::Out;
    /// `e is p`.
    fn is(&mut self, subject: Node<'p, Expr>, pat: Node<'p, Pat>) -> Self::Out;
    /// A quantifier over the members of a set, with its body.
    fn binder(
        &mut self,
        quant: Quant,
        over: InStore<'p, Ranged>,
        body: Node<'p, Expr>,
    ) -> Self::Out;
    /// The member least or greatest by its keys: `which` is `min` or `max`.
    fn keyed(
        &mut self,
        which: Extremum,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
    ) -> Self::Out;
    /// `match E | p → a`.
    fn choice(&mut self, subject: Node<'p, Expr>, arms: InlineParts<'p, Case>) -> Self::Out;
}

/// A refinement, an optional or type arguments written where a value stands.
#[derive(Clone, Copy)]
pub struct TypeInValue<'p> {
    whole: Node<'p, Expr>,
    first: [Option<Id<Expr>>; 2],
    then: &'p [Id<Expr>],
}

impl<'p> TypeInValue<'p> {
    /// The expression, read as a type.
    #[must_use]
    pub const fn whole(self) -> Node<'p, Expr> {
        todo!()
    }

    /// The expressions written in it, in order: an applied type's head and
    /// arguments, an optional's operand, or a refinement's base and predicate.
    pub fn parts(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        todo!()
    }
}

/// What a reader makes of an expression read as a type, one method per
/// form a type is written in.
pub trait TypeFold<'p> {
    /// What the reader makes.
    type Out;

    /// A name or a member path: `whole` is the expression.
    fn type_path(&mut self, whole: Node<'p, Expr>) -> Self::Out;
    /// `T[A, B]`.
    fn type_applied(&mut self, head: Node<'p, Expr>, types: Each<'p, Expr>) -> Self::Out;
    /// `none`.
    fn type_none(&mut self) -> Self::Out;
    /// `T?`.
    fn type_optional(&mut self, of: Node<'p, Expr>) -> Self::Out;
    /// `(A, B, ...)`: a tuple type of two or more elements.
    fn type_tuple(&mut self, items: Each<'p, Expr>) -> Self::Out;
    /// `(T where P)`.
    fn type_refined(&mut self, of: Node<'p, Expr>, pred: Node<'p, Expr>) -> Self::Out;
    /// `A ∪ B`.
    fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Self::Out;
    /// `A ∩ B`.
    fn type_meet(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Self::Out;
    /// An expression written in no form a type is.
    fn untyped(&mut self, whole: Node<'p, Expr>) -> Self::Out;
}

/// What an expression that is no type is, as the words of an error say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExprForm(&'static str);

impl fmt::Display for ExprForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A literal a value is made of: a text, or a number as written.
impl<'p> Node<'p, Expr> {
    /// What `with` makes of the expression, by its form.
    pub fn fold<F: ExprFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }

    /// What `with` makes of the expression read as a type, by the form it
    /// is written in.
    pub fn as_type<F: TypeFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }

    /// The path the expression is, where it is a name with members read of
    /// it: each name with its node, the head first.
    #[must_use]
    pub fn path(self) -> Option<Steps<'p>> {
        todo!()
    }

    /// The event pattern the expression is written as, where it is a
    /// construction among the disjuncts of a rule's `when`, refined into
    /// its pattern when the rule was read.
    #[must_use]
    pub fn event_pattern(self) -> Option<Node<'p, Pat>> {
        todo!()
    }

    /// Where the expression is a construction among the disjuncts of a
    /// rule's `when` whose fields read as no pattern: the error that says
    /// what an occasion's fields take, and, where it binds no `@f`, the
    /// path of its head. Its reader reports the error where it binds an
    /// `@f` and where its head is an event.
    #[must_use]
    pub fn unread_pattern(self) -> Option<(&'p Reported, Option<Steps<'p>>)> {
        todo!()
    }

    /// The name the expression is, where it is one name with no member
    /// read of it.
    #[must_use]
    pub fn name(self) -> Option<Node<'p, Name>> {
        todo!()
    }
}

impl Path {
    /// The path the expression `expr` is, where it is a name with members
    /// read of it.
    pub(crate) fn of_expr(store: &Store, expr: Id<Expr>) -> Option<Path> {
        todo!()
    }
}

impl<'p> Node<'p, Expr> {
    /// The operands of the `∧`s at the top of the expression, in the order
    /// written: the expression alone where it is no conjunction.
    #[must_use]
    pub fn conjuncts(self) -> Vec<Node<'p, Expr>> {
        todo!()
    }

    /// The operands of the `∨`s at the top of the expression, in the order
    /// written: the expression alone where it is no disjunction.
    #[must_use]
    pub fn disjuncts(self) -> Vec<Node<'p, Expr>> {
        todo!()
    }

    /// The operands of the `∪`s at the top of the expression, in the order
    /// written: the expression alone where it is no union.
    #[must_use]
    pub fn union_arms(self) -> Vec<Node<'p, Expr>> {
        todo!()
    }

    fn united(self, out: &mut Vec<Node<'p, Expr>>) {
        todo!()
    }

    /// The head a type is applied to and the types it is applied to, where
    /// the expression is written `T[A, B]`: the expression itself and no
    /// types where it is not.
    #[must_use]
    pub fn type_head(self) -> (Node<'p, Expr>, Each<'p, Expr>) {
        todo!()
    }

    /// What a member is read of and the member, where the expression is
    /// written `of.member`.
    #[must_use]
    pub fn member_read(self) -> Option<(Node<'p, Expr>, Node<'p, Member>)> {
        todo!()
    }

    /// The text the expression is, where it is a text with no hole.
    #[must_use]
    pub fn whole_text(self) -> Option<Box<str>> {
        todo!()
    }

    fn joined(self, by: fn(InfixOp) -> bool, out: &mut Vec<Node<'p, Expr>>) {
        todo!()
    }

    /// The two ends of a range `a .. b`, where the expression is one.
    #[must_use]
    pub fn range_ends(self) -> Option<(Node<'p, Expr>, Node<'p, Expr>)> {
        todo!()
    }

    /// Whether the expression waits for the other side's type, by its form:
    /// a `none`, a text and a collection do, and a name does where
    /// `name_waits` says so.
    pub fn waits(self, mut name_waits: impl FnMut(Node<'p, Name>) -> bool) -> bool {
        todo!()
    }

    fn waits_with(self, name_waits: &mut dyn FnMut(Node<'p, Name>) -> bool) -> bool {
        todo!()
    }

    /// Whether this expression is a binder (`each`, `sum`, `∀`, `∃`, etc.).
    #[must_use]
    pub fn is_binder(self) -> bool {
        todo!()
    }

    /// What the expression is, as an error that it is no type says.
    #[must_use]
    pub fn form(self) -> ExprForm {
        todo!()
    }

    /// The patterns of the `is` tests of the conjunction, whose names the
    /// right of `∧` and `⇒` reads: the one rule of what an `is` binds past
    /// it.
    #[must_use]
    pub fn binds_past(self) -> Vec<Node<'p, Pat>> {
        todo!()
    }
}

impl<'p> InStore<'p, TextNode> {
    /// Each hole, in order.
    pub fn holes(self) -> impl Iterator<Item = Node<'p, Member>> + 'p {
        todo!()
    }

    /// The text it is, where it has no hole.
    #[must_use]
    pub fn whole(self) -> Option<Box<str>> {
        todo!()
    }

    /// The text, each hole by its name, as a template's value holds it.
    #[must_use]
    pub fn named(self) -> TextOf<Name> {
        todo!()
    }
}

impl<'p> InStore<'p, Ranged> {
    /// The names bound to a member, in order.
    #[must_use]
    pub fn vars(self) -> Each<'p, Name> {
        todo!()
    }

    /// The set or the type ranged over.
    #[must_use]
    pub fn set(self) -> Node<'p, Expr> {
        todo!()
    }

    /// The condition a member meets to count.
    #[must_use]
    pub fn filter(self) -> Option<Node<'p, Expr>> {
        todo!()
    }
}

impl<'p> InStore<'p, Key> {
    /// The key's value for a member.
    #[must_use]
    pub fn of(self) -> Node<'p, Expr> {
        todo!()
    }

    /// Whether the greatest comes first.
    #[must_use]
    pub fn desc(self) -> bool {
        todo!()
    }
}

impl<'p> InStore<'p, ExtremeBy> {
    /// Which end of the order: `min` or `max`.
    #[must_use]
    pub fn which(self) -> Extremum {
        todo!()
    }

    /// The members ranged over.
    #[must_use]
    pub fn over(self) -> InStore<'p, Ranged> {
        todo!()
    }

    /// The keys the members are ordered by, in turn.
    #[must_use]
    pub fn keys(self) -> InlineParts<'p, Key> {
        todo!()
    }
}

impl<'p> InStore<'p, Case> {
    /// One pattern for each value matched, none for `else`.
    #[must_use]
    pub fn pats(self) -> Each<'p, Pat> {
        todo!()
    }

    /// Whether the case is the zero-subject catch-all `| _ -> ...`.
    #[must_use]
    pub fn is_catch_all(self) -> bool {
        todo!()
    }

    /// The condition over what the patterns bound.
    #[must_use]
    pub fn when(self) -> Option<Node<'p, Expr>> {
        todo!()
    }

    /// The value the case gives.
    #[must_use]
    pub fn then(self) -> Node<'p, Expr> {
        todo!()
    }
}

impl<'p> InStore<'p, MapEntry> {
    /// The key expression of this map entry.
    #[must_use]
    pub fn key(self) -> Node<'p, Expr> {
        todo!()
    }

    /// The mapped value expression of this map entry.
    #[must_use]
    pub fn mapped(self) -> Node<'p, Expr> {
        todo!()
    }
}

/// What a reader makes of one item between the braces of a constructed
/// value.
pub trait ItemFold<'p> {
    /// What the reader makes.
    type Out;

    /// `f = v`: a field given its value.
    fn given(&mut self, member: Node<'p, Member>, value: Node<'p, Expr>) -> Self::Out;
    /// `f`: the field of that name, given the value the name has.
    fn punned(&mut self, name: Node<'p, Name>) -> Self::Out;
    /// `...e`: every field of a record value.
    fn spread(&mut self, of: Node<'p, Expr>) -> Self::Out;
    /// `@f`: the field bound to a local of its name, which reads only where
    /// the construction is an event pattern.
    fn bound(&mut self, name: Node<'p, Name>) -> Self::Out;
}

impl<'p> InStore<'p, Item> {
    /// What `with` makes of the item, by its form.
    pub fn fold<F: ItemFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> InStore<'p, Item> {
    /// The name of the field the item gives, where it gives one: `f = v`
    /// or `f`, and no spread or `@f`, which gives no value.
    #[must_use]
    pub fn given(self) -> Option<&'p Name> {
        todo!()
    }
}

// Patterns.

/// What a reader makes of a pattern, one method per form.
pub trait PatFold<'p> {
    /// What the reader makes.
    type Out;

    /// `_`.
    fn wild(&mut self) -> Self::Out;
    /// `@x`.
    fn binds(&mut self, name: Node<'p, Name>) -> Self::Out;
    /// `∈ T` or `@x ∈ T`.
    fn in_type(&mut self, bind: Option<Node<'p, Name>>, ty: Node<'p, Expr>) -> Self::Out;
    /// A value by its name, with the fields asked of it between braces.
    fn named(
        &mut self,
        path: InStore<'p, Path>,
        fields: Option<InStore<'p, FieldPats>>,
    ) -> Self::Out;
    /// A number or a range of numbers.
    fn in_range(&mut self, range: InStore<'p, NumPat>) -> Self::Out;
    /// A text.
    fn text_is(&mut self, text: &'p str) -> Self::Out;
    /// `true` or `false`.
    fn truth_is(&mut self, value: bool) -> Self::Out;
    /// `none`.
    fn none_is(&mut self) -> Self::Out;
    /// `{p, q}`: any one of the patterns.
    fn any_of(&mut self, pats: Each<'p, Pat>) -> Self::Out;
    /// A list by its items, and what is done with the items after them.
    fn list(&mut self, items: Each<'p, Pat>, rest: Option<InStore<'p, Rest>>) -> Self::Out;
    /// `(p, q, ...)`: a tuple pattern of two or more elements.
    fn tuple(&mut self, items: Each<'p, Pat>) -> Self::Out;
}

impl<'p> Node<'p, Pat> {
    /// What `with` makes of the pattern, by its form.
    pub fn fold<F: PatFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }

    /// The value the pattern names with the fields it reads, where it
    /// names one.
    #[must_use]
    pub fn named(self) -> Option<(InStore<'p, Path>, Option<InStore<'p, FieldPats>>)> {
        todo!()
    }

    /// The names the pattern binds, in the order written.
    #[must_use]
    pub fn binds(self) -> Vec<Node<'p, Name>> {
        todo!()
    }

    fn bound(self, out: &mut Vec<Node<'p, Name>>) {
        todo!()
    }
}

impl<'p> InStore<'p, NumPat> {
    /// The number, or the least of them.
    #[must_use]
    pub fn low(self) -> InStore<'p, Signed> {
        todo!()
    }

    /// The greatest of them, where the pattern is a range.
    #[must_use]
    pub fn high(self) -> Option<InStore<'p, Signed>> {
        todo!()
    }
}

impl<'p> InStore<'p, Signed> {
    /// Whether a `-` stands before it.
    #[must_use]
    pub fn negative(self) -> bool {
        todo!()
    }

    /// The number, without its sign.
    #[must_use]
    pub fn number(self) -> Num {
        todo!()
    }

    /// The unit written against it.
    #[must_use]
    pub fn unit(self) -> Option<Node<'p, Name>> {
        todo!()
    }
}

impl<'p> InStore<'p, FieldPats> {
    /// The fields matched or bound, in order.
    #[must_use]
    pub fn fields(self) -> InlineParts<'p, FieldPat> {
        todo!()
    }
}

/// What a reader makes of one field of a pattern.
pub trait FieldPatFold<'p> {
    /// What the reader makes.
    type Out;

    /// `f = p`: the pattern its value is matched with.
    fn field_is(&mut self, pat: Node<'p, Pat>) -> Self::Out;
    /// `@f`: the name its value is bound to.
    fn field_bound(&mut self, name: Node<'p, Name>) -> Self::Out;
}

impl<'p> InStore<'p, FieldPat> {
    /// Where the field is named and its name, for `f = p` and `@f` alike.
    #[must_use]
    pub fn member(self) -> (NodeRef, &'p Name) {
        todo!()
    }

    /// What `with` makes of the field, by its form.
    pub fn fold<F: FieldPatFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> InStore<'p, Rest> {
    /// What `with` makes of the rest of a list: `...@x` binds it, and
    /// `etc` matches any.
    pub fn fold<F: PatFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

// Definitions.

/// What a reader makes of what a declaration is defined by.
pub trait DefFold<'p> {
    /// What the reader makes.
    type Out;

    /// `= e`.
    fn value(&mut self, value: Node<'p, Expr>) -> Self::Out;
    /// `= ?`: a value not yet decided.
    fn hole(&mut self, hole: InStore<'p, ValueHole>) -> Self::Out;
    /// `∈ S where P`: any member of a set or value of a type.
    fn free_among(&mut self, set: Node<'p, Expr>, refine: Option<Node<'p, Expr>>) -> Self::Out;
    /// `∈ min x ∈ S by k`: the least or greatest by keys, its ties free.
    fn free_extreme(&mut self, keyed: InStore<'p, ExtremeBy>) -> Self::Out;
    /// The case lines, each the case it read as or the error of one that
    /// did not read.
    fn cases(&mut self, cases: ReadLines<'p, Case>) -> Self::Out;
    /// Nothing on its line and no case lines.
    fn unbound(&mut self) -> Self::Out;
    /// The frame of a definition of an op a step makes.
    fn frame(&mut self, frame: InStore<'p, AnswerFrame>) -> Self::Out;
}

impl<'p> InStore<'p, ValueExpr> {
    /// What `with` makes of the value: an expression or a hole.
    pub fn fold<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> InStore<'p, BoundTo> {
    /// What `with` makes of what a const or a function is bound to.
    pub fn fold<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> Node<'p, FnDecl> {
    /// What `with` makes of the function's definition: what it is bound to
    /// on its line, nothing, or its case lines.
    pub fn define<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl Node<'_, FnDecl> {
    /// Whether the function is defined: by its line or by case lines.
    #[must_use]
    pub fn is_defined(self) -> bool {
        todo!()
    }
}

impl<'p> Node<'p, AnswerDecl> {
    /// Whether the definition holds anything: a value or a frame on its
    /// line, or case lines.
    #[must_use]
    pub fn is_defined(self) -> bool {
        todo!()
    }

    /// The frame its line gives, where it gives one.
    #[must_use]
    pub fn frame(self) -> Option<InStore<'p, AnswerFrame>> {
        todo!()
    }

    /// What `with` makes of the definition: what its line is given, nothing,
    /// or its case lines.
    pub fn define<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> Node<'p, MethodDecl> {
    /// Whether the inherent op holds anything: a value, postcondition, or frame
    /// on its line, or case lines.
    #[must_use]
    pub fn is_defined(self) -> bool {
        todo!()
    }

    /// The frame its line gives, where it gives one.
    #[must_use]
    pub fn frame(self) -> Option<InStore<'p, AnswerFrame>> {
        todo!()
    }

    /// What `with` makes of the inherent op's definition: what its line is
    /// given, nothing, or its case lines.
    pub fn define<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> InStore<'p, AnswerFrame> {
    /// The places it reads, in order.
    #[must_use]
    pub fn reads(self) -> InlineParts<'p, Path> {
        todo!()
    }

    /// The places it writes, in order.
    #[must_use]
    pub fn writes(self) -> InlineParts<'p, Path> {
        todo!()
    }

    /// The effect that undoes it.
    #[must_use]
    pub fn undo(self) -> Option<InStore<'p, Path>> {
        todo!()
    }

    /// The calls it makes, in order.
    #[must_use]
    pub fn calls(self) -> InlineParts<'p, DoCall> {
        todo!()
    }
}

/// What a reader makes of what bounds the values a hole may take.
pub trait HoleBoundFold<'p> {
    /// What the reader makes.
    type Out;

    /// `∈ S`: a member of a set or a value of a type.
    fn among(&mut self, set: Node<'p, Expr>) -> Self::Out;
    /// `where P`: a value `P` holds of.
    fn where_(&mut self, pred: Node<'p, Expr>) -> Self::Out;
}

impl<'p> InStore<'p, HoleBound> {
    /// What `with` makes of the bound, by its form.
    pub fn fold<F: HoleBoundFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> InStore<'p, ValueHole> {
    /// What bounds the value.
    #[must_use]
    pub fn bound(self) -> Option<InStore<'p, HoleBound>> {
        todo!()
    }

    /// The value the code uses until the hole is decided.
    #[must_use]
    pub fn interim(self) -> Option<Node<'p, Expr>> {
        todo!()
    }

    /// Whether the code chooses its value among the members of a set or
    /// the values of a type: `? ∈ S`.
    #[must_use]
    pub(crate) fn chooses_among(self) -> bool {
        todo!()
    }

    /// Whether it states the value the code uses until it is decided.
    #[must_use]
    pub(crate) fn has_interim(self) -> bool {
        todo!()
    }
}

// The lines of a file and of its declarations.

/// What a reader makes of a line that stands under no other.
pub trait TopFold<'p> {
    /// What the reader makes.
    type Out;

    /// An import.
    fn use_(&mut self, decl: Node<'p, UseDecl>) -> Self::Out;
    /// A part of the file's folder.
    fn part(&mut self, part: InStore<'p, PartLine>) -> Self::Out;
    /// A flow.
    fn flow(&mut self, decl: Node<'p, FlowDecl>) -> Self::Out;
    /// A declaration, which its folder exports where `exported` holds.
    fn decl(&mut self, exported: bool, decl: InStore<'p, Decl>) -> Self::Out;
}

impl<'p> InStore<'p, Top> {
    /// What `with` makes of the line, by its form.
    pub fn fold<F: TopFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of a declaration a file, a section or a component
/// holds, one method per form.
pub trait DeclFold<'p> {
    /// What the reader makes.
    type Out;

    /// A section.
    fn section(&mut self, decl: Node<'p, SectionDecl>) -> Self::Out;
    /// A record.
    fn record(&mut self, decl: Node<'p, RecordDecl>) -> Self::Out;
    /// An enum.
    fn enum_(&mut self, decl: Node<'p, EnumDecl>) -> Self::Out;
    /// A type alias or an opaque type.
    fn alias(&mut self, decl: Node<'p, crate::forms::AliasDecl>) -> Self::Out;
    /// A unit.
    fn unit(&mut self, decl: Node<'p, UnitDecl>) -> Self::Out;
    /// A const.
    fn const_(&mut self, decl: Node<'p, ConstDecl>) -> Self::Out;
    /// A var.
    fn var(&mut self, decl: Node<'p, VarDecl>) -> Self::Out;
    /// A function.
    fn fn_(&mut self, decl: Node<'p, FnDecl>) -> Self::Out;
    /// An effect.
    fn effect(&mut self, decl: Node<'p, EffectDecl>) -> Self::Out;
    /// A machine.
    fn machine(&mut self, decl: Node<'p, MachineDecl>) -> Self::Out;
    /// A rule.
    fn rule(&mut self, decl: Node<'p, RuleDecl>) -> Self::Out;
    /// An interface.
    fn interface(&mut self, decl: Node<'p, InterfaceDecl>) -> Self::Out;
    /// A component.
    fn component(&mut self, decl: Node<'p, ComponentDecl>) -> Self::Out;
    /// A declared value of a record.
    fn value(&mut self, decl: Node<'p, ValueDecl>) -> Self::Out;
}

impl<'p> InStore<'p, Decl> {
    /// What `with` makes of the declaration, by its form.
    pub fn fold<F: DeclFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of a node a component owns.
pub trait OwnedFold<'p> {
    /// What the reader makes.
    type Out;

    /// A var.
    fn var(&mut self, decl: Node<'p, VarDecl>) -> Self::Out;
    /// A machine.
    fn machine(&mut self, decl: Node<'p, MachineDecl>) -> Self::Out;
    /// A rule read in the component's scope.
    fn rule(&mut self, decl: Node<'p, RuleDecl>) -> Self::Out;
    /// A function read in the component's scope.
    fn fn_(&mut self, decl: Node<'p, FnDecl>) -> Self::Out;
    /// An effect read in the component's scope.
    fn effect(&mut self, decl: Node<'p, EffectDecl>) -> Self::Out;
}

impl<'p> InStore<'p, Owned> {
    /// What `with` makes of the node, by its form.
    pub fn fold<F: OwnedFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of a part: a line that says more of the node it
/// stands under.
pub trait PartFold<'p> {
    /// What the reader makes.
    type Out;

    /// `via`: an attribute.
    fn via(&mut self, attr: InStore<'p, Attr>) -> Self::Out;
    /// `given`: the checker gives the node's value or meaning, by the role's word.
    fn given(&mut self, word: Node<'p, Name>) -> Self::Out;
}

impl<'p> InStore<'p, PartLine> {
    /// What `with` makes of the part, by its form.
    pub fn fold<F: PartFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// One fold per position of the lines under a node: a method for each form
/// a line there may be.
macro_rules! line_fold {
    ($(
        $(#[$doc:meta])* $fold:ident on $line:ident($inner:ident) {
            $( $(#[$mdoc:meta])* $method:ident: $variant:ident($arg:ty) $(=> $how:ident)?, )*
        }
    )*) => {$(
        $(#[$doc])*
        pub trait $fold<'p> {
            /// What the reader makes.
            type Out;
            $( $(#[$mdoc])* fn $method(&mut self, line: $arg) -> Self::Out; )*
        }

        impl<'p> InStore<'p, $line> {
            /// What `with` makes of the line, by its form.
            pub fn fold<F: $fold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
                let tree = self.tree();
                match &self.value().0 {
                    $( $inner::$variant(at) => with.$method(line_fold!(@hand tree, at $(, $how)?)), )*
                }
            }
        }
    )*};
    (@hand $tree:ident, $at:ident) => { $tree.node(*$at) };
    (@hand $tree:ident, $at:ident, part) => { $tree.part($at) };
    (@hand $tree:ident, $at:ident, include) => { $tree.node($at.0) };
}

/// What a reader makes of a line under a record or a type.
pub trait TypeChildFold<'p> {
    /// What the reader makes.
    type Out;

    /// An interface the type provides.
    fn provides(&mut self, line: Node<'p, ProvidesDecl>) -> Self::Out;
    /// An inherent op declared on the type, exported where `exported` holds.
    fn method(&mut self, exported: bool, line: Node<'p, MethodDecl>) -> Self::Out;
    /// A part.
    fn part(&mut self, line: InStore<'p, PartLine>) -> Self::Out;
}

impl<'p> InStore<'p, TypeChild> {
    /// What `with` makes of the line, by its form.
    pub fn fold<F: TypeChildFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of a line under an enum.
pub trait EnumChildFold<'p> {
    /// What the reader makes.
    type Out;

    /// A subset of its variants.
    fn subset(&mut self, line: Node<'p, SubsetDecl>) -> Self::Out;
    /// An interface the enum provides.
    fn provides(&mut self, line: Node<'p, ProvidesDecl>) -> Self::Out;
    /// An inherent op declared on the enum, exported where `exported` holds.
    fn method(&mut self, exported: bool, line: Node<'p, MethodDecl>) -> Self::Out;
    /// A part.
    fn part(&mut self, line: InStore<'p, PartLine>) -> Self::Out;
}

impl<'p> InStore<'p, EnumChild> {
    /// What `with` makes of the line, by its form.
    pub fn fold<F: EnumChildFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

line_fold! {
    /// What a reader makes of a line under a provision.
    ProvidesFold on ProvidesChild(ProvidesLine) {
        /// The definition of one op.
        answer: Answer(Node<'p, AnswerDecl>),
        /// A part.
        part: Part(InStore<'p, PartLine>) => part,
    }

    /// What a reader makes of a line under a function or an effect.
    BodyFold on BodyLine(Stated) {
        /// A rule over its parameters and what it gives.
        rule: Rule(Node<'p, RuleDecl>),
        /// A part.
        part: Part(InStore<'p, PartLine>) => part,
    }

    /// What a reader makes of a line under a machine.
    MachineFold on MachineChild(MachineLine) {
        /// A transition.
        transition: Transition(Node<'p, Transition>),
        /// A rule read in the machine's scope.
        rule: Rule(Node<'p, RuleDecl>),
        /// A part.
        part: Part(InStore<'p, PartLine>) => part,
    }

    /// What a reader makes of a line under an interface.
    InterfaceFold on InterfaceChild(InterfaceLine) {
        /// An op.
        op: Op(Node<'p, OpDecl>),
        /// `...other[A]`: every op of another interface, at its arguments.
        include: Include(Node<'p, Expr>) => include,
        /// A part.
        part: Part(InStore<'p, PartLine>) => part,
    }
}

impl<'p> InStore<'p, MachineChild> {
    /// The transition the line is, where it is one.
    #[must_use]
    pub fn transition(self) -> Option<Node<'p, Transition>> {
        todo!()
    }
}

/// What a reader makes of a line under a component.
pub trait ComponentFold<'p> {
    /// What the reader makes.
    type Out;

    /// A node it owns, which its folder exports where `exported` holds.
    fn owned(&mut self, exported: bool, owned: InStore<'p, Owned>) -> Self::Out;
    /// A part.
    fn part(&mut self, part: InStore<'p, PartLine>) -> Self::Out;
}

impl<'p> InStore<'p, ComponentChild> {
    /// What `with` makes of the line, by its form.
    pub fn fold<F: ComponentFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of one item between a record's braces.
pub trait SlotFold<'p> {
    /// What the reader makes.
    type Out;

    /// A field.
    fn field(&mut self, field: InStore<'p, FieldDecl>) -> Self::Out;
    /// `...pool[T]`: every field of the record the type names.
    fn spread(&mut self, ty: Node<'p, Expr>) -> Self::Out;
}

impl<'p> InStore<'p, RecordSlot> {
    /// What `with` makes of the item, by its form.
    pub fn fold<F: SlotFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of one step of a `do` list.
pub trait StepFold<'p> {
    /// What the reader makes.
    type Out;

    /// `unwind`: the undo of each effect taken since the initial state.
    fn unwind(&mut self) -> Self::Out;
    /// An effect or an op, with its arguments.
    fn call(&mut self, invoke: InStore<'p, Invoke>) -> Self::Out;
}

impl<'p> InStore<'p, DoCall> {
    /// What `with` makes of the step, by its form.
    pub fn fold<F: StepFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

/// What a reader makes of where a transition goes.
pub trait GoalFold<'p> {
    /// What the reader makes.
    type Out;

    /// A state, a subset or a const of the state enum.
    fn state(&mut self, path: InStore<'p, Path>) -> Self::Out;
    /// `exit`: the instance stops existing.
    fn exit(&mut self) -> Self::Out;
    /// `stay`: the state it is in.
    fn stay(&mut self) -> Self::Out;
    /// `refuse`: the event is refused.
    fn refuse(&mut self) -> Self::Out;
}

impl<'p> InStore<'p, GoesTo> {
    /// What `with` makes of the goal, by its form.
    pub fn fold<F: GoalFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        todo!()
    }
}

impl<'p> InStore<'p, GoesTo> {
    /// The state, subset or const of the state enum the goal names, where
    /// it names one.
    #[must_use]
    pub fn state(self) -> Option<InStore<'p, Path>> {
        todo!()
    }
}

impl<'p> InStore<'p, OpGives> {
    /// The type it gives, where it gives one.
    #[must_use]
    pub fn ty(self) -> Option<Node<'p, Expr>> {
        todo!()
    }

    /// The variants it writes, beside its type or alone, in order.
    #[must_use]
    pub fn variants(self) -> InlineParts<'p, VariantDecl> {
        todo!()
    }
}

// The nodes of declarations.

impl<'p, D: Stored + Headed + 'p> Node<'p, D> {
    /// The head, or why it did not read.
    ///
    /// # Errors
    /// The head did not read.
    pub fn head(self) -> Result<InStore<'p, D::Head>, &'p Reported> {
        todo!()
    }

    /// The lines under it that read, after any case lines, in order.
    pub fn under(self) -> impl Iterator<Item = InStore<'p, D::Under>> + 'p {
        todo!()
    }
}

impl<'p, D: Stored + NamedForm + 'p> Node<'p, D> {
    /// The name it declares. A head that did not read gives the name it
    /// read before its error, and none where it read none.
    #[must_use]
    pub fn name(self) -> Option<Node<'p, Name>> {
        todo!()
    }
}

impl<'p> Node<'p, Transition> {
    /// Each case of a transition whose head read, as its condition where it
    /// has one and its target, in order. A transition on one line is one
    /// case with no condition. A case line or a case head that did not
    /// read gives no case.
    #[must_use]
    pub fn cases(self) -> Vec<(Option<Node<'p, Expr>>, bool, InStore<'p, Target>)> {
        todo!()
    }

    /// The parts under each case line that read, in order.
    pub fn case_parts(self) -> impl Iterator<Item = InStore<'p, PartLine>> + 'p {
        todo!()
    }
}

impl<'p> Node<'p, EnumDecl> {
    /// The variants in order. A variant's line that did not read is not one
    /// of them.
    pub fn variants(self) -> impl Iterator<Item = InStore<'p, VariantDecl>> + 'p {
        todo!()
    }
}

impl<'p> Node<'p, RecordDecl> {
    /// The type each spread between the record's braces names, in order.
    pub fn spreads(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        todo!()
    }
}

impl<'p> Node<'p, InterfaceDecl> {
    /// The interface each include under the interface names, in order.
    pub fn includes(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        todo!()
    }
}

impl<'p> Node<'p, UseDecl> {
    /// The folder or module.
    #[must_use]
    pub fn path(self) -> InStore<'p, Path> {
        todo!()
    }

    /// The names of it the file writes bare. With none, the file writes its
    /// names after the path's last part.
    #[must_use]
    pub fn names(self) -> Option<Each<'p, Name>> {
        todo!()
    }
}

// The heads and the parts of declarations: each answer a handle or a value.

/// The answers of a head's name, its type parameters and its type.
macro_rules! answers {
    ($($head:ident { $($field:ident: $kind:ident $(as $doc:literal)?,)* })*) => {$(
        impl<'p> InStore<'p, $head> {
            $( answers!(@one $field $kind); )*
        }
    )*};
    (@one $field:ident name) => {
        /// The name it declares.
        #[must_use]
        pub fn $field(self) -> Node<'p, Name> {
            self.tree().node(self.value().$field)
        }
    };
    (@one $field:ident names) => {
        /// The names it writes, in order.
        #[must_use]
        pub fn $field(self) -> Each<'p, Name> {
            self.tree().each_many(Some(&self.value().$field))
        }
    };
    (@one $field:ident some_names) => {
        /// The names it writes, in order.
        #[must_use]
        pub fn $field(self) -> Each<'p, Name> {
            self.tree().each_many(self.value().$field.as_ref())
        }
    };
    (@one $field:ident some_name) => {
        /// The name it writes, where it writes one.
        #[must_use]
        pub fn $field(self) -> Option<Node<'p, Name>> {
            self.value().$field.map(|name| self.tree().node(name))
        }
    };
    (@one $field:ident params) => {
        /// The type parameters, in order.
        #[must_use]
        pub fn $field(self) -> InlineParts<'p, TypeParamDecl> {
            self.tree().many_parts(self.value().$field.as_ref())
        }
    };
    (@one $field:ident expr) => {
        /// The expression it writes there.
        #[must_use]
        pub fn $field(self) -> Node<'p, Expr> {
            self.tree().node(self.value().$field)
        }
    };
    (@one $field:ident some_expr) => {
        /// The expression it writes there, where it writes one.
        #[must_use]
        pub fn $field(self) -> Option<Node<'p, Expr>> {
            self.value().$field.map(|expr| self.tree().node(expr))
        }
    };
    (@one $field:ident path) => {
        /// The path it writes there.
        #[must_use]
        pub fn $field(self) -> InStore<'p, Path> {
            self.tree().part(&self.value().$field)
        }
    };
    (@one $field:ident some_path) => {
        /// The path it writes there, where it writes one.
        #[must_use]
        pub fn $field(self) -> Option<InStore<'p, Path>> {
            self.value().$field.as_ref().map(|path| self.tree().part(path))
        }
    };
    (@one $field:ident paths) => {
        /// The paths it writes there, in order.
        #[must_use]
        pub fn $field(self) -> InlineParts<'p, Path> {
            self.tree().many_parts(Some(&self.value().$field))
        }
    };
    (@one $field:ident some_paths) => {
        /// The paths it writes there, in order.
        #[must_use]
        pub fn $field(self) -> InlineParts<'p, Path> {
            self.tree().many_parts(self.value().$field.as_ref())
        }
    };
    (@one $field:ident calls) => {
        /// The calls it makes, in order.
        #[must_use]
        pub fn $field(self) -> InlineParts<'p, DoCall> {
            self.tree().many_parts(self.value().$field.as_ref())
        }
    };
    (@one $field:ident attrs) => {
        /// Its attributes, in order.
        #[must_use]
        pub fn $field(self) -> InlineParts<'p, Attr> {
            self.tree().parts(&self.value().$field)
        }
    };
    (@one $field:ident grade) => {
        /// How strongly it binds.
        #[must_use]
        pub fn $field(self) -> Grade {
            self.value().$field
        }
    };
    (@one $field:ident invoke) => {
        /// What it names, with the arguments it is given.
        #[must_use]
        pub fn $field(self) -> InStore<'p, Invoke> {
            self.tree().part(&self.value().$field)
        }
    };
}

answers! {
    RecordHead { params: params, invariant: some_expr, }
    EnumHead { params: params, }
    SubsetHead { of: names, }
    AliasOf { params: params, ty: expr, }
    ConstHead { ty: expr, }
    TypedName { name: name, ty: expr, }
    TypeParamDecl { name: name, default: some_expr, }
    Signature { types: params, result: some_expr, }
    MethodHead { types: params, result: some_expr, }
    MethodParam { name: name, ty: some_expr, }
    EffectHead { reads: some_paths, writes: some_paths, undo: some_path, calls: calls, }
    ForEach { name: name, of: path, }
    MachineHead {
        owner: some_path, refines: some_path, over: path, on: some_expr,
        initial: name, terminal: some_names,
    }
    Target { calls: calls, gives: some_expr, }
    TransitionHead { grade: grade, from: paths, when: some_expr, }
    RuleHead { of: some_path, grade: grade, by: some_name, when: some_expr, }
    InterfaceHead { params: params, }
    FlowHead { from: path, to: path, }
    AnswerHead { op: name, }
    ProvidesHead { of: expr, }
    OpHead { reads: some_path, writes: some_paths, }
    OpInput { name: some_name, ty: expr, }
    FieldDecl { attrs: attrs, ty: expr, }
    VariantDecl { name: name, attrs: attrs, }
}

impl<'p> InStore<'p, RecordHead> {
    /// Whether the record is marked `opaque` (private fields by default).
    #[must_use]
    pub fn is_opaque(self) -> bool {
        todo!()
    }

    /// What stands between the record's braces.
    #[must_use]
    pub fn slots(self) -> InStore<'p, Slots> {
        todo!()
    }
}

impl InStore<'_, FieldDecl> {
    /// Whether the field is explicitly marked `pub`.
    #[must_use]
    pub fn is_pub(self) -> bool {
        todo!()
    }
}

impl<'p> InStore<'p, Slots> {
    /// The fields and spreads, in order.
    #[must_use]
    pub fn slots(self) -> InlineParts<'p, RecordSlot> {
        todo!()
    }

    /// The fields, in order, without the spreads.
    pub fn fields(self) -> impl Iterator<Item = InStore<'p, FieldDecl>> + 'p {
        todo!()
    }

    /// Whether `etc` says the record has more than the design states.
    #[must_use]
    pub fn has_etc(self) -> bool {
        todo!()
    }
}

impl<'p> InStore<'p, FieldDecl> {
    /// The field's name.
    #[must_use]
    pub fn name(self) -> Node<'p, Member> {
        todo!()
    }

    /// The value of the field a constructed value leaves out.
    #[must_use]
    pub fn default(self) -> Option<InStore<'p, ValueExpr>> {
        todo!()
    }

    /// The word of the role the field fills, where the checker gives its type.
    #[must_use]
    pub fn given(self) -> Option<Node<'p, Name>> {
        todo!()
    }
}

impl<'p> InStore<'p, VariantDecl> {
    /// The type each spread between its braces names, in order.
    pub fn spreads(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        todo!()
    }

    /// The fields it writes itself, in order, without the spreads.
    pub fn fields(self) -> impl Iterator<Item = InStore<'p, FieldDecl>> + 'p {
        todo!()
    }

    /// What stands between its braces, none where it has none.
    #[must_use]
    pub fn slots(self) -> Option<InStore<'p, Slots>> {
        todo!()
    }
}

impl<'p> InStore<'p, AliasHead> {
    /// What it names, none where it is opaque.
    #[must_use]
    pub fn of(self) -> Option<InStore<'p, AliasOf>> {
        todo!()
    }
}

impl<'p> InStore<'p, UnitHead> {
    /// How many of which other unit one of it is.
    #[must_use]
    pub fn quantity(self) -> Option<(Decimal, Node<'p, Name>)> {
        todo!()
    }
}

impl<'p> InStore<'p, ConstHead> {
    /// What it is bound to.
    #[must_use]
    pub fn is(self) -> InStore<'p, BoundTo> {
        todo!()
    }
}

impl<'p> InStore<'p, Signature> {
    /// The parameters, in order.
    #[must_use]
    pub fn params(self) -> InlineParts<'p, TypedName> {
        todo!()
    }
}

impl<'p> InStore<'p, MethodHead> {
    /// The parameters, in order. Empty: it takes nothing.
    #[must_use]
    pub fn params(self) -> InlineParts<'p, MethodParam> {
        todo!()
    }
}

impl<'p> InStore<'p, Invoke> {
    /// The effect, the op or the selector.
    #[must_use]
    pub fn of(self) -> InStore<'p, Path> {
        todo!()
    }

    /// The arguments, none where the line writes no parentheses, and empty
    /// where it writes them with nothing between.
    #[must_use]
    pub fn args(self) -> Option<Each<'p, Expr>> {
        todo!()
    }
}

impl<'p> InStore<'p, EffectHead> {
    /// What it takes and gives.
    #[must_use]
    pub fn sig(self) -> InStore<'p, Signature> {
        todo!()
    }
}

impl<'p> InStore<'p, MachineHead> {
    /// What it does with an event no transition takes.
    #[must_use]
    pub fn otherwise(self) -> Option<Otherwise> {
        todo!()
    }

    /// The collection it runs an instance for each member of.
    #[must_use]
    pub fn each(self) -> Option<InStore<'p, ForEach>> {
        todo!()
    }
}

impl<'p> InStore<'p, Target> {
    /// Where it goes.
    #[must_use]
    pub fn to(self) -> InStore<'p, GoesTo> {
        todo!()
    }
}

impl<'p> InStore<'p, TransitionHead> {
    /// The events that take it, in order.
    #[must_use]
    pub fn on(self) -> Each<'p, Pat> {
        todo!()
    }
}

impl<'p> InStore<'p, RuleHead> {
    /// What it states.
    #[must_use]
    pub fn then(self) -> Node<'p, Expr> {
        todo!()
    }
}

impl<'p> InStore<'p, OpHead> {
    /// What it takes, in order. Empty: it takes nothing.
    #[must_use]
    pub fn inputs(self) -> InlineParts<'p, OpInput> {
        todo!()
    }

    /// What it gives. With none, it gives nothing.
    #[must_use]
    pub fn result(self) -> Option<InStore<'p, OpResult>> {
        todo!()
    }
}

impl InStore<'_, OpInput> {
    /// Whether it takes many, one after another.
    #[must_use]
    pub fn streams(self) -> bool {
        todo!()
    }
}

impl<'p> InStore<'p, OpResult> {
    /// Whether it gives many, one after another.
    #[must_use]
    pub fn streams(self) -> bool {
        todo!()
    }

    /// The type or the variants it gives.
    #[must_use]
    pub fn gives(self) -> InStore<'p, OpGives> {
        todo!()
    }
}

impl<'p> InStore<'p, FlowHead> {
    /// The ops and events it carries, in order.
    #[must_use]
    pub fn carries(self) -> InlineParts<'p, Path> {
        todo!()
    }

    /// Whether `etc` says it carries more than the design states.
    #[must_use]
    pub fn carries_more(self) -> bool {
        todo!()
    }
}

impl<'p> InStore<'p, ValueHead> {
    /// The record it is a value of.
    #[must_use]
    pub fn record(self) -> InStore<'p, Path> {
        todo!()
    }

    /// The fields given, in the order written.
    #[must_use]
    pub fn items(self) -> InlineParts<'p, Item> {
        todo!()
    }
}

impl<'p> InStore<'p, Attr> {
    /// The record the attribute is a value of.
    #[must_use]
    pub fn record(self) -> InStore<'p, Path> {
        todo!()
    }

    /// The fields given, in the order written.
    #[must_use]
    pub fn items(self) -> InlineParts<'p, Item> {
        todo!()
    }
}

impl<'p> InStore<'p, Path> {
    /// Each of its names with its node, the head first.
    #[must_use]
    pub fn steps(self) -> Steps<'p> {
        todo!()
    }

    /// Its first name, which a scope resolves.
    #[must_use]
    pub fn head(self) -> Node<'p, Name> {
        todo!()
    }

    /// Each member read of what is before it, in turn.
    #[must_use]
    pub fn members(self) -> Each<'p, Member> {
        todo!()
    }

    /// The node of its last name, which says what the whole path names.
    #[must_use]
    pub fn last(self) -> NodeRef {
        todo!()
    }
}
