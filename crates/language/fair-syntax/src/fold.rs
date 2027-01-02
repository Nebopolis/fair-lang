//! The folds another crate reads a file's forms through, and the facts its
//! handles answer. Each fold has one method per form at its position, and
//! the handle's `fold` is the one match that picks it: a reader implements
//! the fold once, at its one crossing, and builds its own values there.

use std::fmt;

use fair_base::{Decimal, Name};
use fair_lang_base::{Id, Reported};

use crate::expression::{
    Bounding, Built, CollectionKind, Construct, Expr, ExprKind, ExtremeBy, Extremum, HoleBound,
    Item, ItemIs, Key, MapEntry, Quant, Ranged, TheOne, ValueExpr, ValueHole, Valued, exprs,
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
use crate::tree::{Forks, Grows, NodeId, Origin, Unnoted as _};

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
    /// The body for each member of a set, in the order of its keys.
    fn ordered(
        &mut self,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
        body: Node<'p, Expr>,
    ) -> Self::Out;
    /// `the x ∈ S where P`: the one member of S that P holds of.
    fn the(&mut self, one: InStore<'p, TheOne>) -> Self::Out;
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
        self.whole
    }

    /// The expressions written in it, in order: an applied type's head and
    /// arguments, an optional's operand, or a refinement's base and predicate.
    pub fn parts(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        let tree = self.whole.tree();
        self.first
            .into_iter()
            .flatten()
            .chain(self.then.iter().copied())
            .map(move |id| tree.node(id))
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

/// What an expression has to be told by what stands beside it. Of values written
/// side by side, one that needs less is read before one that needs more.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Needs {
    /// Its type, as a `none`, a text and an empty list do.
    of_type: bool,
    /// Whether a name in it is the value it declares or the name itself.
    of_name: bool,
    /// Nothing, though a type that is known beside it is the one it is read as: it is
    /// a list, a set or a map written out.
    is_written: bool,
}

impl Needs {
    /// Nothing: it reads as one type.
    pub const NOTHING: Self = Self {
        of_type: false,
        of_name: false,
        is_written: false,
    };
    /// Its type.
    pub const TYPE: Self = Self {
        of_type: true,
        ..Self::NOTHING
    };
    /// Whether it is a value or the name of one.
    pub const NAME: Self = Self {
        of_name: true,
        ..Self::NOTHING
    };
    const WRITTEN: Self = Self {
        is_written: true,
        ..Self::NOTHING
    };

    /// Whether what stands beside it says how it is read.
    #[must_use]
    pub const fn is_to_be_told(self) -> bool {
        self.of_type || self.of_name
    }

    /// Whether what stands beside it says if a name in it is a value or the name.
    #[must_use]
    pub const fn is_of_name(self) -> bool {
        self.of_name
    }

    const fn and(self, other: Self) -> Self {
        Self {
            of_type: self.of_type || other.of_type,
            of_name: self.of_name || other.of_name,
            is_written: self.is_written || other.is_written,
        }
    }
}

/// What an expression that is no type is, as the words of an error say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExprForm(&'static str);

impl fmt::Display for ExprForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A literal a value is made of: a text, or a number as written.
impl<'p> Node<'p, Expr> {
    /// What `with` makes of the expression, by its form.
    pub fn fold<F: ExprFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.get().0 {
            ExprKind::Name(name) => with.name(tree.node(*name)),
            ExprKind::None => with.none(),
            ExprKind::Truth(truth) => with.truth(truth.value()),
            ExprKind::Number(number) => {
                with.number(*number, number.unit().map(|unit| tree.node(unit)))
            }
            ExprKind::Text(text) => with.text(tree.part(text)),
            ExprKind::Collection(collection) => {
                with.collection(collection.kind, tree.each(&collection.items))
            }
            ExprKind::Map(map) => with.map(tree.parts(&map.entries)),
            ExprKind::Tuple(tuple) => with.tuple(tree.each(&tuple.items)),
            ExprKind::Apply(apply) => with.type_written(TypeInValue {
                whole: self,
                first: [Some(apply.head), Some(apply.types.first)],
                then: &apply.types.rest,
            }),
            ExprKind::Optional(optional) => with.type_written(TypeInValue {
                whole: self,
                first: [Some(optional.0), None],
                then: &[],
            }),
            ExprKind::Refine(refine) => with.type_written(TypeInValue {
                whole: self,
                first: [Some(refine.of), Some(refine.pred)],
                then: &[],
            }),
            ExprKind::Field(field) => with.field(self, tree.node(field.of), tree.node(field.name)),
            ExprKind::TupleIndex(ti) => with.tuple_index(tree.node(ti.of), ti.index),
            ExprKind::Prime(prime) => with.prime(tree.node(prime.0)),
            ExprKind::Call(call) => with.call(tree.node(call.callee), tree.each(&call.args)),
            ExprKind::Build(Construct { head, items }) => {
                let items = tree.noted_parts(items);
                match head.0 {
                    Built::Asked => with.build_asked(items),
                    Built::Named(head) => with.build_of(tree.node(head), items),
                }
            }
            ExprKind::Prefix(prefix) => with.prefix(prefix.op, tree.node(prefix.of)),
            ExprKind::Within(within) => with.within(tree.node(within.bound), tree.node(within.of)),
            ExprKind::Infix(infix) => {
                with.infix(tree.node(infix.left), infix.op, tree.node(infix.right))
            }
            ExprKind::Is(is) => with.is(tree.node(is.subject), tree.node(is.pat)),
            ExprKind::Binder(binder) => with.binder(
                binder.quant,
                tree.part(&binder.over),
                tree.node(binder.body),
            ),
            ExprKind::Keyed(keyed) => with.keyed(
                Extremum::of(keyed.which),
                tree.part(&keyed.over),
                tree.many_parts(Some(&keyed.keys)),
            ),
            ExprKind::Ordered(ordered) => with.ordered(
                tree.part(&ordered.over),
                tree.many_parts(Some(&ordered.keys)),
                tree.node(ordered.body),
            ),
            ExprKind::The(one) => with.the(tree.part(one)),
            ExprKind::Match(choice) => with.choice(
                tree.node(choice.subject),
                tree.many_parts(Some(&choice.arms)),
            ),
        }
    }

    /// What `with` makes of the expression read as a type, by the form it
    /// is written in.
    pub fn as_type<F: TypeFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.get().0 {
            ExprKind::Name(_) | ExprKind::Field(_) => with.type_path(self),
            ExprKind::Apply(apply) => {
                with.type_applied(tree.node(apply.head), tree.each_many(Some(&apply.types)))
            }
            ExprKind::None => with.type_none(),
            ExprKind::Optional(optional) => with.type_optional(tree.node(optional.0)),
            ExprKind::Tuple(tuple) => with.type_tuple(tree.each(&tuple.items)),
            ExprKind::Refine(refine) => {
                with.type_refined(tree.node(refine.of), tree.node(refine.pred))
            }
            ExprKind::Infix(infix) if infix.op.is_union() => {
                with.type_union(tree.node(infix.left), tree.node(infix.right))
            }
            ExprKind::Infix(infix) if infix.op.is_inter() => {
                with.type_meet(tree.node(infix.left), tree.node(infix.right))
            }
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => with.untyped(self),
        }
    }

    /// The path the expression is, where it is a name with members read of
    /// it: each name with its node, the head first.
    #[must_use]
    pub fn path(self) -> Option<Steps<'p>> {
        let tree = self.tree();
        let path = Path::of_expr(tree.store, self.place().slot)?;
        let head = tree.node(path.head);
        let tail = (path.rest.iter())
            .map(|member| {
                let member = tree.node(*member);
                (member.at(), member.name())
            })
            .collect();
        Some(Steps::of(tree, (head.at(), head.name()), tail))
    }

    /// The event pattern the expression is written as, where it is a
    /// construction among the disjuncts of a rule's `when`, refined into
    /// its pattern when the rule was read.
    #[must_use]
    pub fn event_pattern(self) -> Option<Node<'p, Pat>> {
        let tree = self.tree();
        let pat = tree.store.occasions.pat(self.place().slot)?;
        Some(tree.node(pat))
    }

    /// Where the expression is a construction among the disjuncts of a
    /// rule's `when` whose fields read as no pattern: the error that says
    /// what an occasion's fields take, and, where it binds no `@f`, the
    /// path of its head. Its reader reports the error where it binds an
    /// `@f` and where its head is an event.
    #[must_use]
    pub fn unread_pattern(self) -> Option<(&'p Reported, Option<Steps<'p>>)> {
        let tree = self.tree();
        let (head, why) = tree.store.occasions.unread(self.place().slot)?;
        let head = match head {
            Some(head) => Some(tree.node(head).path()?),
            None => None,
        };
        Some((why, head))
    }

    /// The name the expression is, where it is one name with no member
    /// read of it.
    #[must_use]
    pub fn name(self) -> Option<Node<'p, Name>> {
        if let ExprKind::Name(head) = &self.get().0 {
            Some(self.tree().node(*head))
        } else {
            None
        }
    }
}

impl Path {
    /// It as an expression, made without text in `store`.
    pub(crate) fn expr(&self, store: &mut Store) -> Id<Expr> {
        let head = Expr(ExprKind::Name(self.head));
        let mut at = Grows::<Expr>::nodes_mut(store).alloc(head, Origin::Made);
        for name in &self.rest {
            let field = exprs::Field {
                of: at,
                name: *name,
            };
            at = Grows::<Expr>::nodes_mut(store).alloc(Expr(ExprKind::Field(field)), Origin::Made);
        }
        at
    }

    /// The path the expression `expr` is, where it is a name with members
    /// read of it.
    pub(crate) fn of_expr(store: &Store, expr: Id<Expr>) -> Option<Path> {
        let mut rest = Vec::new();
        let mut at = expr;
        loop {
            match &store.get(at).0 {
                ExprKind::Name(head) => {
                    rest.reverse();
                    return Some(Path { head: *head, rest });
                }
                ExprKind::Field(field) => {
                    rest.push(field.name);
                    at = field.of;
                }
                ExprKind::Truth(_)
                | ExprKind::Number(_)
                | ExprKind::Text(_)
                | ExprKind::Collection(_)
                | ExprKind::Map(_)
                | ExprKind::Tuple(_)
                | ExprKind::TupleIndex(_)
                | ExprKind::None
                | ExprKind::Refine(_)
                | ExprKind::Prime(_)
                | ExprKind::Optional(_)
                | ExprKind::Apply(_)
                | ExprKind::Call(_)
                | ExprKind::Build(_)
                | ExprKind::Prefix(_)
                | ExprKind::Within(_)
                | ExprKind::Infix(_)
                | ExprKind::Is(_)
                | ExprKind::Binder(_)
                | ExprKind::Keyed(_)
                | ExprKind::Ordered(_)
                | ExprKind::The(_)
                | ExprKind::Match(_) => return None,
            }
        }
    }
}

impl<'p> Node<'p, Expr> {
    /// The operands of the `∧`s at the top of the expression, in the order
    /// written: the expression alone where it is no conjunction.
    #[must_use]
    pub fn conjuncts(self) -> Vec<Node<'p, Expr>> {
        let mut out = Vec::new();
        self.joined(InfixOp::is_and, &mut out);
        out
    }

    /// The operands of the `∨`s at the top of the expression, in the order
    /// written: the expression alone where it is no disjunction.
    #[must_use]
    pub fn disjuncts(self) -> Vec<Node<'p, Expr>> {
        let mut out = Vec::new();
        self.joined(InfixOp::is_or, &mut out);
        out
    }

    /// The operands of the `∪`s at the top of the expression, in the order
    /// written: the expression alone where it is no union.
    #[must_use]
    pub fn union_arms(self) -> Vec<Node<'p, Expr>> {
        let mut out = Vec::new();
        self.united(&mut out);
        out
    }

    fn united(self, out: &mut Vec<Node<'p, Expr>>) {
        match &self.get().0 {
            ExprKind::Infix(infix) if infix.op.is_union() => {
                self.tree().node(infix.left).united(out);
                self.tree().node(infix.right).united(out);
            }
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => out.push(self),
        }
    }

    /// The head a type is applied to and the types it is applied to, where
    /// the expression is written `T[A, B]`: the expression itself and no
    /// types where it is not.
    #[must_use]
    pub fn type_head(self) -> (Node<'p, Expr>, Each<'p, Expr>) {
        let tree = self.tree();
        match &self.get().0 {
            ExprKind::Apply(apply) => (tree.node(apply.head), tree.each_many(Some(&apply.types))),
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => (self, tree.each(&[])),
        }
    }

    /// What a member is read of and the member, where the expression is
    /// written `of.member`.
    #[must_use]
    pub fn member_read(self) -> Option<(Node<'p, Expr>, Node<'p, Member>)> {
        let tree = self.tree();
        match &self.get().0 {
            ExprKind::Field(field) => Some((tree.node(field.of), tree.node(field.name))),
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Refine(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => None,
        }
    }

    /// The text the expression is, where it is a text with no hole.
    #[must_use]
    pub fn whole_text(self) -> Option<Box<str>> {
        match &self.get().0 {
            ExprKind::Text(text) => text.whole(),
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => None,
        }
    }

    fn joined(self, by: fn(InfixOp) -> bool, out: &mut Vec<Node<'p, Expr>>) {
        match &self.get().0 {
            ExprKind::Infix(infix) if by(infix.op) => {
                self.tree().node(infix.left).joined(by, out);
                self.tree().node(infix.right).joined(by, out);
            }
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => out.push(self),
        }
    }

    /// The two ends of a range `a .. b`, where the expression is one.
    #[must_use]
    pub fn range_ends(self) -> Option<(Node<'p, Expr>, Node<'p, Expr>)> {
        match &self.get().0 {
            ExprKind::Infix(infix) if matches!(infix.op.0, Between::Range) => {
                Some((self.tree().node(infix.left), self.tree().node(infix.right)))
            }
            ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => None,
        }
    }

    /// What the expression has to be told by what stands beside it, by its form
    /// and the parts of a literal. `of_path` says it of a path.
    pub fn needs(self, of_path: &mut dyn FnMut(Steps<'p>) -> Needs) -> Needs {
        if let Some(path) = self.path() {
            return of_path(path);
        }
        let mut all_of = |parts: &[Id<Expr>]| {
            let each = parts.iter().map(|part| self.tree().node(*part));
            let needs = each.map(|part| part.needs(of_path));
            needs.reduce(Needs::and).unwrap_or(Needs::TYPE)
        };
        match &self.get().0 {
            ExprKind::None | ExprKind::Text(_) => Needs::TYPE,
            ExprKind::Collection(of) => all_of(&of.items).and(Needs::WRITTEN),
            ExprKind::Map(of) => {
                let parts = of.entries.iter().flat_map(|one| [one.key, one.value]);
                all_of(&parts.collect::<Vec<_>>()).and(Needs::WRITTEN)
            }
            ExprKind::Tuple(of) => all_of(&of.items),
            ExprKind::Name(_)
            | ExprKind::Truth(_)
            | ExprKind::Number(_)
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => Needs::NOTHING,
        }
    }

    /// What the expression is, as an error that it is no type says.
    #[must_use]
    pub fn form(self) -> ExprForm {
        ExprForm(match &self.get().0 {
            ExprKind::Truth(_) => "a truth value",
            ExprKind::Number(_) => "a number",
            ExprKind::Text(_) => "a text",
            ExprKind::Collection(collection) => match collection.kind {
                CollectionKind::Set => "a set",
                CollectionKind::List => "a list",
            },
            ExprKind::Map(_) => "a map",
            ExprKind::TupleIndex(_) => "a tuple element",
            ExprKind::Prime(_) => "a value after the step",
            ExprKind::Call(_) => "a call",
            ExprKind::Build(_) => "a constructed value",
            ExprKind::Prefix(_) | ExprKind::Infix(_) | ExprKind::Within(_) => "an operator's value",
            ExprKind::Is(_) => "a test",
            ExprKind::Binder(_) | ExprKind::Keyed(_) | ExprKind::Ordered(_) | ExprKind::The(_) => {
                "a quantifier"
            }
            ExprKind::Match(_) => "a match",
            ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Tuple(_)
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_) => "a type",
        })
    }

    /// Each expression that stands where a rule states an outcome: the whole of
    /// its `then`, a side of `∧`, the right of `⇒`, or the body of a `match`
    /// arm, at any depth of those alone.
    #[must_use]
    pub fn outcomes(self) -> Vec<NodeRef> {
        let mut stated = Vec::new();
        let mut open = vec![self];
        while let Some(at) = open.pop() {
            let tree = at.tree();
            match &at.get().0 {
                ExprKind::Infix(infix) if infix.op.is_and() => {
                    open.extend([tree.node(infix.right), tree.node(infix.left)]);
                }
                ExprKind::Infix(infix) if infix.op.is_implies() => {
                    open.push(tree.node(infix.right));
                }
                ExprKind::Match(form) => {
                    let arms = tree.many_parts(Some(&form.arms));
                    open.extend(arms.map(InStore::<Case>::then));
                }
                ExprKind::Truth(_)
                | ExprKind::Number(_)
                | ExprKind::Text(_)
                | ExprKind::Collection(_)
                | ExprKind::Map(_)
                | ExprKind::Tuple(_)
                | ExprKind::Name(_)
                | ExprKind::None
                | ExprKind::Refine(_)
                | ExprKind::Field(_)
                | ExprKind::TupleIndex(_)
                | ExprKind::Prime(_)
                | ExprKind::Optional(_)
                | ExprKind::Apply(_)
                | ExprKind::Call(_)
                | ExprKind::Build(_)
                | ExprKind::Prefix(_)
                | ExprKind::Within(_)
                | ExprKind::Infix(_)
                | ExprKind::Is(_)
                | ExprKind::Binder(_)
                | ExprKind::Keyed(_)
                | ExprKind::Ordered(_)
                | ExprKind::The(_) => stated.push(at.at()),
            }
        }
        stated
    }

    /// The patterns of the `is` tests of the conjunction, whose names the
    /// right of `∧` and `⇒` reads: the one rule of what an `is` binds past
    /// it.
    #[must_use]
    pub fn binds_past(self) -> Vec<Node<'p, Pat>> {
        let mut tested = Vec::new();
        let mut open = vec![self];
        while let Some(at) = open.pop() {
            match &at.get().0 {
                ExprKind::Is(is) => tested.push(at.tree().node(is.pat)),
                ExprKind::Infix(infix) if infix.op.is_and() => {
                    open.extend([at.tree().node(infix.right), at.tree().node(infix.left)]);
                }
                ExprKind::Truth(_)
                | ExprKind::Number(_)
                | ExprKind::Text(_)
                | ExprKind::Collection(_)
                | ExprKind::Map(_)
                | ExprKind::Tuple(_)
                | ExprKind::Name(_)
                | ExprKind::None
                | ExprKind::Refine(_)
                | ExprKind::Field(_)
                | ExprKind::TupleIndex(_)
                | ExprKind::Prime(_)
                | ExprKind::Optional(_)
                | ExprKind::Apply(_)
                | ExprKind::Call(_)
                | ExprKind::Build(_)
                | ExprKind::Prefix(_)
                | ExprKind::Within(_)
                | ExprKind::Infix(_)
                | ExprKind::Binder(_)
                | ExprKind::Keyed(_)
                | ExprKind::Ordered(_)
                | ExprKind::The(_)
                | ExprKind::Match(_) => {}
            }
        }
        tested
    }
}

impl<'p> InStore<'p, TextNode> {
    /// Each hole, in order.
    pub fn holes(self) -> impl Iterator<Item = Node<'p, Member>> + 'p {
        let tree = self.tree();
        self.value().holes().copied().map(move |id| tree.node(id))
    }

    /// The text it is, where it has no hole.
    #[must_use]
    pub fn whole(self) -> Option<Box<str>> {
        self.value().whole()
    }

    /// The text, each hole by its name, as a template's value holds it.
    #[must_use]
    pub fn named(self) -> TextOf<Name> {
        self.value().named(self.store())
    }
}

impl<'p> InStore<'p, Ranged> {
    /// The names bound to a member, in order.
    #[must_use]
    pub fn vars(self) -> Each<'p, Name> {
        self.tree().each_many(Some(&self.value().vars))
    }

    /// The set or the type ranged over.
    #[must_use]
    pub fn set(self) -> Node<'p, Expr> {
        self.tree().node(self.value().set)
    }

    /// The condition a member meets to count.
    #[must_use]
    pub fn filter(self) -> Option<Node<'p, Expr>> {
        self.value().filter.map(|filter| self.tree().node(filter))
    }
}

impl<'p> InStore<'p, Key> {
    /// The key's value for a member.
    #[must_use]
    pub fn of(self) -> Node<'p, Expr> {
        self.tree().node(self.value().of)
    }

    /// Whether the greatest comes first.
    #[must_use]
    pub fn desc(self) -> bool {
        self.value().desc.is_some()
    }
}

impl<'p> InStore<'p, TheOne> {
    /// The name bound to a member.
    #[must_use]
    pub fn var(self) -> Node<'p, Name> {
        self.tree().node(self.value().var)
    }

    /// The set or the type it is of.
    #[must_use]
    pub fn set(self) -> Node<'p, Expr> {
        self.tree().node(self.value().set)
    }

    /// The condition.
    #[must_use]
    pub fn filter(self) -> Node<'p, Expr> {
        self.tree().node(self.value().filter)
    }
}

impl<'p> InStore<'p, ExtremeBy> {
    /// Which end of the order: `min` or `max`.
    #[must_use]
    pub fn which(self) -> Extremum {
        Extremum::of(self.value().which)
    }

    /// The members ranged over.
    #[must_use]
    pub fn over(self) -> InStore<'p, Ranged> {
        self.tree().part(&self.value().over)
    }

    /// The keys the members are ordered by, in turn.
    #[must_use]
    pub fn keys(self) -> InlineParts<'p, Key> {
        self.tree().many_parts(Some(&self.value().keys))
    }
}

impl<'p> InStore<'p, Case> {
    /// One pattern for each value matched, none for `else`.
    #[must_use]
    pub fn pats(self) -> Each<'p, Pat> {
        self.tree().each_many(self.value().pats.many())
    }

    /// Whether the case is the zero-subject catch-all `| _ -> ...`.
    #[must_use]
    pub fn is_catch_all(self) -> bool {
        let Some(many) = self.value().pats.many() else {
            return false;
        };
        many.rest.is_empty() && matches!(self.store().get(many.first).0, PatIs::Wild)
    }

    /// The condition over what the patterns bound.
    #[must_use]
    pub fn when(self) -> Option<Node<'p, Expr>> {
        self.value().when.map(|when| self.tree().node(when))
    }

    /// The value the case gives.
    #[must_use]
    pub fn then(self) -> Node<'p, Expr> {
        self.tree().node(self.value().then)
    }
}

impl<'p> InStore<'p, MapEntry> {
    /// The key expression of this map entry.
    #[must_use]
    pub fn key(self) -> Node<'p, Expr> {
        self.tree().node(self.value().key)
    }

    /// The mapped value expression of this map entry.
    #[must_use]
    pub fn mapped(self) -> Node<'p, Expr> {
        self.tree().node(self.value().value)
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
        let tree = self.tree();
        match &self.value().0 {
            ItemIs::Field(given) => with.given(tree.node(given.name), tree.node(given.value)),
            ItemIs::Pun(name) => with.punned(tree.node(*name)),
            ItemIs::Spread(of) => with.spread(tree.node(*of)),
            ItemIs::Bound(name) => with.bound(tree.node(*name)),
        }
    }
}

impl<'p> InStore<'p, Item> {
    /// The name of the field the item gives, where it gives one: `f = v`
    /// or `f`, and no spread or `@f`, which gives no value.
    #[must_use]
    pub fn given(self) -> Option<&'p Name> {
        let tree = self.tree();
        match &self.value().0 {
            ItemIs::Field(given) => Some(tree.node(given.name).name()),
            ItemIs::Pun(name) => Some(tree.node(*name).name()),
            ItemIs::Spread(_) | ItemIs::Bound(_) => None,
        }
    }

    /// What the value it gives a field has to be told by the other fields.
    pub fn needs(self, of_path: &mut dyn FnMut(Steps<'p>) -> Needs) -> Needs {
        let tree = self.tree();
        match &self.value().0 {
            ItemIs::Field(given) => tree.node(given.value).needs(of_path),
            ItemIs::Pun(name) => {
                let name = tree.node(*name);
                of_path(Steps::of(tree, (name.at(), name.name()), Vec::new()))
            }
            ItemIs::Spread(_) | ItemIs::Bound(_) => Needs::NOTHING,
        }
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
        let tree = self.tree();
        match &self.get().0 {
            PatIs::Wild => with.wild(),
            PatIs::Bind(bind) => match bind.in_ty {
                Some(ty) => with.in_type(Some(tree.node(bind.name)), tree.node(ty)),
                None => with.binds(tree.node(bind.name)),
            },
            PatIs::In(ty) => with.in_type(None, tree.node(*ty)),
            PatIs::Named(named) => with.named(
                tree.part(&named.path),
                named.fields.as_ref().map(|fields| tree.part(fields)),
            ),
            PatIs::Number(range) => with.in_range(tree.part(range)),
            PatIs::Text(text) => with.text_is(text),
            PatIs::Truth(truth) => with.truth_is(truth.value()),
            PatIs::None => with.none_is(),
            PatIs::Set(pats) => with.any_of(tree.each_many(Some(pats))),
            PatIs::List(list) => with.list(
                tree.each(&list.items),
                list.rest.as_ref().map(|rest| tree.part(rest)),
            ),
            PatIs::Tuple(tuple) => with.tuple(tree.each(&tuple.items)),
        }
    }

    /// The value the pattern names with the fields it reads, where it
    /// names one.
    #[must_use]
    pub fn named(self) -> Option<(InStore<'p, Path>, Option<InStore<'p, FieldPats>>)> {
        let tree = self.tree();
        match &self.get().0 {
            PatIs::Named(named) => Some((
                tree.part(&named.path),
                named.fields.as_ref().map(|fields| tree.part(fields)),
            )),
            PatIs::Wild
            | PatIs::Bind(_)
            | PatIs::In(_)
            | PatIs::Number(_)
            | PatIs::Text(_)
            | PatIs::Truth(_)
            | PatIs::None
            | PatIs::Set(_)
            | PatIs::List(_)
            | PatIs::Tuple(_) => None,
        }
    }

    /// The names the pattern binds, in the order written.
    #[must_use]
    pub fn binds(self) -> Vec<Node<'p, Name>> {
        let mut out = Vec::new();
        self.bound(&mut out);
        out
    }

    fn bound(self, out: &mut Vec<Node<'p, Name>>) {
        let tree = self.tree();
        match &self.get().0 {
            PatIs::Bind(bind) => out.push(tree.node(bind.name)),
            PatIs::Named(named) => {
                for field in named.fields.iter().flat_map(|fields| &fields.fields) {
                    match &field.0 {
                        FieldPatIs::Is(is) => tree.node(is.pat).bound(out),
                        FieldPatIs::Bind(name) => out.push(tree.node(*name)),
                    }
                }
            }
            PatIs::Set(pats) => {
                for pat in pats.iter() {
                    tree.node(*pat).bound(out);
                }
            }
            PatIs::List(list) => {
                for pat in &list.items {
                    tree.node(*pat).bound(out);
                }
                if let Some(Rest(RestIs::Bind(name))) = &list.rest {
                    out.push(tree.node(*name));
                }
            }
            PatIs::Tuple(tuple) => {
                for pat in &tuple.items {
                    tree.node(*pat).bound(out);
                }
            }
            PatIs::Wild
            | PatIs::In(_)
            | PatIs::Number(_)
            | PatIs::Text(_)
            | PatIs::Truth(_)
            | PatIs::None => {}
        }
    }
}

impl<'p> InStore<'p, NumPat> {
    /// The number, or the least of them.
    #[must_use]
    pub fn low(self) -> InStore<'p, Signed> {
        self.tree().part(&self.value().low)
    }

    /// The greatest of them, where the pattern is a range.
    #[must_use]
    pub fn high(self) -> Option<InStore<'p, Signed>> {
        self.value()
            .high
            .as_ref()
            .map(|high| self.tree().part(high))
    }
}

impl<'p> InStore<'p, Signed> {
    /// Whether a `-` stands before it.
    #[must_use]
    pub fn negative(self) -> bool {
        self.value().sign.is_some()
    }

    /// The number, without its sign.
    #[must_use]
    pub fn number(self) -> Num {
        self.value().number
    }

    /// The unit written against it.
    #[must_use]
    pub fn unit(self) -> Option<Node<'p, Name>> {
        self.value()
            .number
            .unit()
            .map(|unit| self.tree().node(unit))
    }
}

impl<'p> InStore<'p, FieldPats> {
    /// The fields matched or bound, in order.
    #[must_use]
    pub fn fields(self) -> InlineParts<'p, FieldPat> {
        self.tree().parts(&self.value().fields)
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
        let tree = self.tree();
        match &self.value().0 {
            FieldPatIs::Is(is) => {
                let member: Node<'p, Member> = tree.node(is.name);
                (member.at(), member.name())
            }
            FieldPatIs::Bind(name) => {
                let name: Node<'p, Name> = tree.node(*name);
                (name.at(), name.name())
            }
        }
    }

    /// What `with` makes of the field, by its form.
    pub fn fold<F: FieldPatFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.value().0 {
            FieldPatIs::Is(is) => with.field_is(tree.node(is.pat)),
            FieldPatIs::Bind(name) => with.field_bound(tree.node(*name)),
        }
    }
}

impl<'p> InStore<'p, Rest> {
    /// What `with` makes of the rest of a list: `...@x` binds it, and
    /// `etc` matches any.
    pub fn fold<F: PatFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        match &self.value().0 {
            RestIs::Bind(name) => with.binds(self.tree().node(*name)),
            RestIs::Etc(_) => with.wild(),
        }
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
        match &self.value().0 {
            Valued::Hole(hole) => with.hole(self.tree().part(hole)),
            Valued::Expr(value) => with.value(self.tree().node(*value)),
        }
    }
}

impl<'p> InStore<'p, BoundTo> {
    /// What `with` makes of what a const or a function is bound to.
    pub fn fold<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.value().0 {
            BoundExpr::Is(value) => tree.part(value).fold(with),
            BoundExpr::Free(free) => match &free.0 {
                Free::Keyed(keyed) => with.free_extreme(tree.part(keyed)),
                Free::In(set) => with.free_among(
                    tree.node(set.set),
                    set.refine.map(|refine| tree.node(refine)),
                ),
            },
        }
    }
}

impl<'p> Node<'p, FnDecl> {
    /// What `with` makes of the function's definition: what it is bound to
    /// on its line, nothing, or its case lines.
    pub fn define<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.get().head.0 {
            Forks::Line(_, Some(bound)) => tree.part(bound).fold(with),
            Forks::Line(_, None) => with.unbound(),
            Forks::Under(..) | Forks::Failed(..) => {
                with.cases(tree.lines(self.get().head.cases_parts()))
            }
        }
    }
}

impl Node<'_, FnDecl> {
    /// Whether the function is defined: by its line or by case lines.
    #[must_use]
    pub fn is_defined(self) -> bool {
        self.get().head.0.is_defined()
    }
}

impl<'p> Node<'p, AnswerDecl> {
    /// Whether the definition holds anything: a value or a frame on its
    /// line, or case lines.
    #[must_use]
    pub fn is_defined(self) -> bool {
        self.get().head.0.is_defined()
    }

    /// The frame its line gives, where it gives one.
    #[must_use]
    pub fn frame(self) -> Option<InStore<'p, AnswerFrame>> {
        let tree = self.tree();
        match &self.get().head.0 {
            Forks::Line(_, Some(bound)) => match &bound.0 {
                Answered::Frame(frame) => Some(tree.part(frame)),
                Answered::Is(_) => None,
            },
            Forks::Line(_, None) | Forks::Under(..) | Forks::Failed(..) => None,
        }
    }

    /// What `with` makes of the definition: what its line is given, nothing,
    /// or its case lines.
    pub fn define<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.get().head.0 {
            Forks::Line(_, Some(bound)) => match &bound.0 {
                Answered::Is(value) => tree.part(value).fold(with),
                Answered::Frame(frame) => with.frame(tree.part(frame)),
            },
            Forks::Line(_, None) => with.unbound(),
            Forks::Under(..) | Forks::Failed(..) => {
                with.cases(tree.lines(self.get().head.cases_parts()))
            }
        }
    }
}

impl<'p> Node<'p, MethodDecl> {
    /// Whether the inherent op holds anything: a value, postcondition, or frame
    /// on its line, or case lines.
    #[must_use]
    pub fn is_defined(self) -> bool {
        self.get().head.0.is_defined()
    }

    /// The frame its line gives, where it gives one.
    #[must_use]
    pub fn frame(self) -> Option<InStore<'p, AnswerFrame>> {
        let tree = self.tree();
        match &self.get().head.0 {
            Forks::Line(_, Some(bound)) => match &bound.0 {
                MethodBoundIs::Frame(frame) => Some(tree.part(frame)),
                MethodBoundIs::Is(_) | MethodBoundIs::Free(_) => None,
            },
            Forks::Line(_, None) | Forks::Under(..) | Forks::Failed(..) => None,
        }
    }

    /// What `with` makes of the inherent op's definition: what its line is
    /// given, nothing, or its case lines.
    pub fn define<F: DefFold<'p> + ?Sized>(self, with: &mut F) -> F::Out {
        let tree = self.tree();
        match &self.get().head.0 {
            Forks::Line(_, Some(bound)) => match &bound.0 {
                MethodBoundIs::Is(value) => tree.part(value).fold(with),
                MethodBoundIs::Free(free) => match &free.0 {
                    Free::Keyed(keyed) => with.free_extreme(tree.part(keyed)),
                    Free::In(set) => with.free_among(
                        tree.node(set.set),
                        set.refine.map(|refine| tree.node(refine)),
                    ),
                },
                MethodBoundIs::Frame(frame) => with.frame(tree.part(frame)),
            },
            Forks::Line(_, None) => with.unbound(),
            Forks::Under(..) | Forks::Failed(..) => {
                with.cases(tree.lines(self.get().head.cases_parts()))
            }
        }
    }
}

impl<'p> InStore<'p, AnswerFrame> {
    /// The places it reads, in order.
    #[must_use]
    pub fn reads(self) -> InlineParts<'p, Path> {
        self.tree().many_parts(self.value().reads())
    }

    /// The places it writes, in order.
    #[must_use]
    pub fn writes(self) -> InlineParts<'p, Path> {
        self.tree().many_parts(self.value().writes())
    }

    /// The effect that undoes it.
    #[must_use]
    pub fn undo(self) -> Option<InStore<'p, Path>> {
        self.value()
            .undo
            .as_ref()
            .map(|undo| self.tree().part(undo))
    }

    /// The calls it makes, in order.
    #[must_use]
    pub fn calls(self) -> InlineParts<'p, DoCall> {
        self.tree().many_parts(self.value().calls.as_ref())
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
        match &self.value().0 {
            Bounding::In(among) => with.among(self.tree().node(among.0)),
            Bounding::Where(pred) => with.where_(self.tree().node(pred.0)),
        }
    }
}

impl<'p> InStore<'p, ValueHole> {
    /// What bounds the value.
    #[must_use]
    pub fn bound(self) -> Option<InStore<'p, HoleBound>> {
        self.value()
            .bound
            .as_ref()
            .map(|bound| self.tree().part(bound))
    }

    /// The value the code uses until the hole is decided.
    #[must_use]
    pub fn interim(self) -> Option<Node<'p, Expr>> {
        self.value()
            .interim
            .map(|interim| self.tree().node(interim))
    }

    /// Whether the code chooses its value among the members of a set or
    /// the values of a type: `? ∈ S`.
    #[must_use]
    pub(crate) fn chooses_among(self) -> bool {
        matches!(self.value().bound, Some(HoleBound(Bounding::In(_))))
    }

    /// Whether it states the value the code uses until it is decided.
    #[must_use]
    pub(crate) fn has_interim(self) -> bool {
        self.value().interim.is_some()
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
        let tree = self.tree();
        match &self.value().0 {
            TopLine::Use(id) => with.use_(tree.node(*id)),
            TopLine::Part(part) => with.part(tree.part(part)),
            TopLine::Flow(id) => with.flow(tree.node(*id)),
            TopLine::Decl(marked) => with.decl(marked.exported(), tree.part(&marked.decl)),
        }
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
        let tree = self.tree();
        match &self.value().0 {
            DeclIs::Section(id) => with.section(tree.node(*id)),
            DeclIs::Record(id) => with.record(tree.node(*id)),
            DeclIs::Enum(id) => with.enum_(tree.node(*id)),
            DeclIs::Alias(id) => with.alias(tree.node(*id)),
            DeclIs::Unit(id) => with.unit(tree.node(*id)),
            DeclIs::Const(id) => with.const_(tree.node(*id)),
            DeclIs::Var(id) => with.var(tree.node(*id)),
            DeclIs::Fn(id) => with.fn_(tree.node(*id)),
            DeclIs::Effect(id) => with.effect(tree.node(*id)),
            DeclIs::Machine(id) => with.machine(tree.node(*id)),
            DeclIs::Rule(id) => with.rule(tree.node(*id)),
            DeclIs::Interface(id) => with.interface(tree.node(*id)),
            DeclIs::Component(id) => with.component(tree.node(*id)),
            DeclIs::Value(id) => with.value(tree.node(*id)),
        }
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
        let tree = self.tree();
        match &self.value().0 {
            Owns::Var(id) => with.var(tree.node(*id)),
            Owns::Machine(id) => with.machine(tree.node(*id)),
            Owns::Rule(id) => with.rule(tree.node(*id)),
            Owns::Fn(id) => with.fn_(tree.node(*id)),
            Owns::Effect(id) => with.effect(tree.node(*id)),
        }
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
        let tree = self.tree();
        match &self.value().0 {
            PartIs::Via(attr) => with.via(tree.part(attr)),
            PartIs::Given(given) => with.given(tree.node(given.word)),
        }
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
        let tree = self.tree();
        match &self.value().0 {
            TypeLine::Provides(id) => with.provides(tree.node(*id)),
            TypeLine::Method(marked) => with.method(marked.exported(), tree.node(marked.decl)),
            TypeLine::Part(part) => with.part(tree.part(part)),
        }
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
        let tree = self.tree();
        match &self.value().0 {
            EnumLine::Subset(id) => with.subset(tree.node(*id)),
            EnumLine::Provides(id) => with.provides(tree.node(*id)),
            EnumLine::Method(marked) => with.method(marked.exported(), tree.node(marked.decl)),
            EnumLine::Part(part) => with.part(tree.part(part)),
        }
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
        match &self.value().0 {
            MachineLine::Transition(id) => Some(self.tree().node(*id)),
            MachineLine::Rule(_) | MachineLine::Part(_) => None,
        }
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
        let tree = self.tree();
        match &self.value().0 {
            ComponentLine::Owned(marked) => with.owned(marked.exported(), tree.part(&marked.decl)),
            ComponentLine::Part(part) => with.part(tree.part(part)),
        }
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
        match &self.value().0 {
            SlotLine::Field(field) => with.field(self.tree().part(field)),
            SlotLine::Spread(spread) => with.spread(self.tree().node(spread.0)),
        }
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
        match &self.value().0 {
            Step::Unwind => with.unwind(),
            Step::Call(invoke) => with.call(self.tree().part(invoke)),
        }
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
        match &self.value().0 {
            Goal::State(path) => with.state(self.tree().part(path)),
            Goal::Exit => with.exit(),
            Goal::Stay => with.stay(),
            Goal::Refuse => with.refuse(),
        }
    }
}

impl<'p> InStore<'p, GoesTo> {
    /// The state, subset or const of the state enum the goal names, where
    /// it names one.
    #[must_use]
    pub fn state(self) -> Option<InStore<'p, Path>> {
        match &self.value().0 {
            Goal::State(path) => Some(self.tree().part(path)),
            Goal::Exit | Goal::Stay | Goal::Refuse => None,
        }
    }
}

impl<'p> InStore<'p, OpGives> {
    /// The type it gives, where it gives one.
    #[must_use]
    pub fn ty(self) -> Option<Node<'p, Expr>> {
        match &self.value().0 {
            Gives::Typed(typed) => Some(self.tree().node(typed.ty)),
            Gives::Variants(_) => None,
        }
    }

    /// The variants it writes, beside its type or alone, in order.
    #[must_use]
    pub fn variants(self) -> InlineParts<'p, VariantDecl> {
        match &self.value().0 {
            Gives::Typed(typed) => self.tree().parts(&typed.variants),
            Gives::Variants(variants) => self.tree().many_parts(Some(variants)),
        }
    }
}

// The nodes of declarations.

impl<'p, D: Stored + Headed + 'p> Node<'p, D> {
    /// The head, or why it did not read.
    ///
    /// # Errors
    /// The head did not read.
    pub fn head(self) -> Result<InStore<'p, D::Head>, &'p Reported> {
        match HeadOf::head(self.get()) {
            Ok(head) => Ok(self.tree().part(head)),
            Err(failed) => Err(&failed.why),
        }
    }

    /// The lines under it that read, after any case lines, in order.
    pub fn under(self) -> impl Iterator<Item = InStore<'p, D::Under>> + 'p {
        let tree = self.tree();
        HeadOf::under(self.get())
            .iter()
            .filter_map(|line| line.is().ok())
            .map(move |line| tree.part(line))
    }
}

impl<'p, D: Stored + NamedForm + 'p> Node<'p, D> {
    /// The name it declares. A head that did not read gives the name it
    /// read before its error, and none where it read none.
    #[must_use]
    pub fn name(self) -> Option<Node<'p, Name>> {
        let name = Named::name(self.get(), self.tree().store)?;
        Some(self.tree().node(name))
    }
}

impl<'p> Node<'p, Transition> {
    /// Each case of a transition whose head read, as its condition where it
    /// has one and its target, in order. A transition on one line is one
    /// case with no condition. A case line or a case head that did not
    /// read gives no case.
    #[must_use]
    pub fn cases(self) -> Vec<(Option<Node<'p, Expr>>, bool, InStore<'p, Target>)> {
        let tree = self.tree();
        match &self.get().head.0 {
            Forks::Line(_, target) => vec![(None, false, tree.part(target))],
            Forks::Under(_, cases) => (cases.iter())
                .filter_map(|case| case.is().ok()?.head.as_ref().ok())
                .map(|branch| {
                    let guard = branch.guard.when().map(|when| tree.node(when));
                    (guard, branch.guard.is_or(), tree.part(&branch.target))
                })
                .collect(),
            Forks::Failed(..) => Vec::new(),
        }
    }

    /// Whether the transition is written with `|` case lines under its head.
    #[must_use]
    pub fn is_branched(self) -> bool {
        matches!(self.get().head.0, Forks::Under(..))
    }

    /// Each case of a branched transition that read, with its 0-based case
    /// index and the parts written directly under that case line.
    #[must_use]
    pub fn case_parts_each(self) -> Vec<(u32, Vec<InStore<'p, PartLine>>)> {
        let tree = self.tree();
        let Forks::Under(_, cases) = &self.get().head.0 else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut nth = 0u32;
        for case in cases.iter() {
            let Ok(over) = case.is() else { continue };
            if over.head.is_err() {
                continue;
            }
            let parts = over
                .under
                .iter()
                .filter_map(|line| line.is().ok())
                .map(|part| tree.part(part))
                .collect();
            out.push((nth, parts));
            nth = nth.saturating_add(1);
        }
        out
    }

    /// The parts under each case line that read, in order.
    pub fn case_parts(self) -> impl Iterator<Item = InStore<'p, PartLine>> + 'p {
        let tree = self.tree();
        self.get()
            .head
            .cases()
            .filter_map(|case| case.is().ok())
            .flat_map(|case| &case.under)
            .filter_map(|line| line.is().ok())
            .map(move |part| tree.part(part))
    }
}

impl<'p> Node<'p, EnumDecl> {
    /// The variants in order. A variant's line that did not read is not one
    /// of them.
    pub fn variants(self) -> impl Iterator<Item = InStore<'p, VariantDecl>> + 'p {
        let tree = self.tree();
        self.get().variants().map(move |variant| tree.part(variant))
    }
}

impl<'p> Node<'p, RecordDecl> {
    /// The type each spread between the record's braces names, in order.
    pub fn spreads(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        let tree = self.tree();
        let slots = self.get().head.as_ref().ok().map(|head| &head.slots.slots);
        slots
            .into_iter()
            .flat_map(|slots| slots.unnoted())
            .filter_map(|slot| match &slot.0 {
                SlotLine::Spread(spread) => Some(spread.0),
                SlotLine::Field(_) => None,
            })
            .map(move |id| tree.node(id))
    }
}

impl<'p> Node<'p, InterfaceDecl> {
    /// The interface each include under the interface names, in order.
    pub fn includes(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        let tree = self.tree();
        self.get()
            .under
            .iter()
            .filter_map(|line| line.is().ok())
            .filter_map(|line| match &line.0 {
                InterfaceLine::Include(include) => Some(include.0),
                InterfaceLine::Op(_) | InterfaceLine::Part(_) => None,
            })
            .map(move |id| tree.node(id))
    }
}

impl<'p> Node<'p, UseDecl> {
    /// The folder or module.
    #[must_use]
    pub fn path(self) -> InStore<'p, Path> {
        self.tree().part(&self.get().path)
    }

    /// The names of it the file writes bare. With none, the file writes its
    /// names after the path's last part.
    #[must_use]
    pub fn names(self) -> Option<Each<'p, Name>> {
        let names = self.get().names.as_ref()?;
        Some(self.tree().each_many(Some(names)))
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
        owner: some_path, over: path, on: some_path,
        initial: name, terminal: some_names,
    }
    Target { calls: calls, gives: some_expr, }
    TransitionHead { from: paths, when: some_expr, }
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
        self.value().opaque.is_some()
    }

    /// What stands between the record's braces.
    #[must_use]
    pub fn slots(self) -> InStore<'p, Slots> {
        self.tree().part(&self.value().slots)
    }
}

impl InStore<'_, FieldDecl> {
    /// Whether the field is explicitly marked `pub`.
    #[must_use]
    pub fn is_pub(self) -> bool {
        self.value().vis.is_some()
    }
}

impl<'p> InStore<'p, Slots> {
    /// The fields and spreads, in order.
    #[must_use]
    pub fn slots(self) -> InlineParts<'p, RecordSlot> {
        self.tree().noted_parts(&self.value().slots)
    }

    /// The fields, in order, without the spreads.
    pub fn fields(self) -> impl Iterator<Item = InStore<'p, FieldDecl>> + 'p {
        let tree = self.tree();
        self.value().fields().map(move |field| tree.part(field))
    }

    /// Whether `etc` says the record has more than the design states.
    #[must_use]
    pub fn has_etc(self) -> bool {
        self.value().etc.is_some()
    }
}

impl<'p> InStore<'p, FieldDecl> {
    /// The field's name.
    #[must_use]
    pub fn name(self) -> Node<'p, Member> {
        self.tree().node(self.value().name)
    }

    /// The value of the field a constructed value leaves out.
    #[must_use]
    pub fn default(self) -> Option<InStore<'p, ValueExpr>> {
        self.value()
            .default
            .as_ref()
            .map(|value| self.tree().part(value))
    }

    /// The word of the role the field fills, where the checker gives its type.
    #[must_use]
    pub fn given(self) -> Option<Node<'p, Name>> {
        let given = self.value().given.as_ref()?;
        Some(self.tree().node(given.word))
    }
}

impl<'p> InStore<'p, VariantDecl> {
    /// The type each spread between its braces names, in order.
    pub fn spreads(self) -> impl Iterator<Item = Node<'p, Expr>> + 'p {
        let tree = self.tree();
        let slots = self.value().fields.as_ref().map(|slots| &slots.slots);
        (slots.into_iter())
            .flat_map(|slots| slots.unnoted())
            .filter_map(|slot| match &slot.0 {
                SlotLine::Spread(spread) => Some(spread.0),
                SlotLine::Field(_) => None,
            })
            .map(move |id| tree.node(id))
    }

    /// The fields it writes itself, in order, without the spreads.
    pub fn fields(self) -> impl Iterator<Item = InStore<'p, FieldDecl>> + 'p {
        self.slots().into_iter().flat_map(InStore::<Slots>::fields)
    }

    /// What stands between its braces, none where it has none.
    #[must_use]
    pub fn slots(self) -> Option<InStore<'p, Slots>> {
        let slots = self.value().fields.as_ref()?;
        Some(self.tree().part(slots))
    }
}

impl<'p> InStore<'p, AliasHead> {
    /// What it names, none where it is opaque.
    #[must_use]
    pub fn of(self) -> Option<InStore<'p, AliasOf>> {
        self.value().of.as_ref().map(|of| self.tree().part(of))
    }
}

impl<'p> InStore<'p, UnitHead> {
    /// How many of which other unit one of it is.
    #[must_use]
    pub fn quantity(self) -> Option<(Decimal, Node<'p, Name>)> {
        let of = self.value().of.as_ref()?;
        Some((of.value(), self.tree().node(*of.unit())))
    }
}

impl<'p> InStore<'p, ConstHead> {
    /// What it is bound to.
    #[must_use]
    pub fn is(self) -> InStore<'p, BoundTo> {
        self.tree().part(&self.value().is)
    }
}

impl<'p> InStore<'p, Signature> {
    /// The parameters, in order.
    #[must_use]
    pub fn params(self) -> InlineParts<'p, TypedName> {
        self.tree().many_parts(self.value().params.as_ref())
    }
}

impl<'p> InStore<'p, MethodHead> {
    /// The parameters, in order. Empty: it takes nothing.
    #[must_use]
    pub fn params(self) -> InlineParts<'p, MethodParam> {
        self.tree().parts(&self.value().params)
    }
}

impl<'p> InStore<'p, Invoke> {
    /// The effect, the op or the selector.
    #[must_use]
    pub fn of(self) -> InStore<'p, Path> {
        self.tree().part(&self.value().of)
    }

    /// The arguments, none where the line writes no parentheses, and empty
    /// where it writes them with nothing between.
    #[must_use]
    pub fn args(self) -> Option<Each<'p, Expr>> {
        let args = self.value().args.as_ref()?;
        Some(self.tree().each(args))
    }
}

impl<'p> InStore<'p, EffectHead> {
    /// What it takes and gives.
    #[must_use]
    pub fn sig(self) -> InStore<'p, Signature> {
        self.tree().part(&self.value().sig)
    }
}

impl<'p> InStore<'p, MachineHead> {
    /// What it does with an event no transition takes.
    #[must_use]
    pub fn otherwise(self) -> Option<Otherwise> {
        self.value().otherwise
    }

    /// The collection it runs an instance for each member of.
    #[must_use]
    pub fn each(self) -> Option<InStore<'p, ForEach>> {
        self.value()
            .each
            .as_ref()
            .map(|each| self.tree().part(each))
    }
}

impl<'p> InStore<'p, Target> {
    /// Where it goes.
    #[must_use]
    pub fn to(self) -> InStore<'p, GoesTo> {
        self.tree().part(&self.value().to)
    }
}

impl<'p> InStore<'p, TransitionHead> {
    /// The events that take it, in order.
    #[must_use]
    pub fn on(self) -> Each<'p, Pat> {
        self.tree().each_many(Some(&self.value().on))
    }
}

impl<'p> InStore<'p, RuleHead> {
    /// What it states.
    #[must_use]
    pub fn then(self) -> Node<'p, Expr> {
        self.tree().node(self.value().then)
    }
}

impl<'p> InStore<'p, OpHead> {
    /// What it takes, in order. Empty: it takes nothing.
    #[must_use]
    pub fn inputs(self) -> InlineParts<'p, OpInput> {
        self.tree().parts(&self.value().inputs)
    }

    /// What it gives. With none, it gives nothing.
    #[must_use]
    pub fn result(self) -> Option<InStore<'p, OpResult>> {
        self.value()
            .result
            .as_ref()
            .map(|result| self.tree().part(result))
    }
}

impl InStore<'_, OpInput> {
    /// Whether it takes many, one after another.
    #[must_use]
    pub fn streams(self) -> bool {
        self.value().stream.is_some()
    }
}

impl<'p> InStore<'p, OpResult> {
    /// Whether it gives many, one after another.
    #[must_use]
    pub fn streams(self) -> bool {
        self.value().stream.is_some()
    }

    /// The type or the variants it gives.
    #[must_use]
    pub fn gives(self) -> InStore<'p, OpGives> {
        self.tree().part(&self.value().gives)
    }
}

impl<'p> InStore<'p, FlowHead> {
    /// The ops and events it carries, in order.
    #[must_use]
    pub fn carries(self) -> InlineParts<'p, Path> {
        self.tree().parts(&self.value().carries.items)
    }

    /// Whether `etc` says it carries more than the design states.
    #[must_use]
    pub fn carries_more(self) -> bool {
        self.value().carries.etc.is_some()
    }
}

impl<'p> InStore<'p, ValueHead> {
    /// The record it is a value of.
    #[must_use]
    pub fn record(self) -> InStore<'p, Path> {
        self.tree().part(&self.value().value.head)
    }

    /// The fields given, in the order written.
    #[must_use]
    pub fn items(self) -> InlineParts<'p, Item> {
        self.tree().noted_parts(&self.value().value.items)
    }
}

impl<'p> InStore<'p, Attr> {
    /// The record the attribute is a value of.
    #[must_use]
    pub fn record(self) -> InStore<'p, Path> {
        self.tree().part(&self.value().head)
    }

    /// The fields given, in the order written.
    #[must_use]
    pub fn items(self) -> InlineParts<'p, Item> {
        self.tree().noted_parts(&self.value().items)
    }
}

impl<'p> InStore<'p, Path> {
    /// Each of its names with its node, the head first.
    #[must_use]
    pub fn steps(self) -> Steps<'p> {
        let (path, tree) = (self.value(), self.tree());
        let head = tree.node(path.head);
        let tail = path
            .rest
            .iter()
            .map(|member| {
                let member = tree.node(*member);
                (member.at(), member.name())
            })
            .collect();
        Steps::of(tree, (head.at(), head.name()), tail)
    }

    /// Its first name, which a scope resolves.
    #[must_use]
    pub fn head(self) -> Node<'p, Name> {
        self.tree().node(self.value().head)
    }

    /// Each member read of what is before it, in turn.
    #[must_use]
    pub fn members(self) -> Each<'p, Member> {
        self.tree().each(&self.value().rest)
    }

    /// The node of its last name, which says what the whole path names.
    #[must_use]
    pub fn last(self) -> NodeRef {
        NodeId {
            file: self.tree().file,
            slot: self.value().last(),
        }
    }
}
