//! The expressions of the language, as tree types and the grammar that
//! reads and writes them. A type is an expression: where a type is asked,
//! the rule `TYPE` reads the forms of an expression that stand there, into
//! the nodes the expression rules read them into, so a text has one tree
//! wherever it stands. A later stage says whether a name is a type.
//!
//! A bracket before an operand is a literal or a group, and a bracket after
//! one applies: `f(a)` calls, `T[A]` gives type arguments and `r { f = v }`
//! constructs. The tree holds no node for a group.

use fair_base::{Is, Name};
use fair_lang_base::{Diagnosed, Id, Leaf};

use crate::climb::{Applied, Applies, OneOf, Tokens};
use crate::member::{
    Member, MemberWord, MemberWordReading, OnMemberWord, PlainMember, WordMember, keyword, member,
};
use crate::ops::{InfixOp, Level, PrefixOp};
use crate::pattern::{Case, CaseRule, Pat, PatRule, Truth, bind};
use crate::shape::{
    Compose, First, Hole, Ident, Link, LinkReading, Lit, More, NameLex, NumberLex, OnLink, Terminal,
};
use crate::store::Store;
use crate::text::{TextLex, TextNode};
use crate::token::{Num, Punct};
use crate::tree::{Grows, Holds, Many, Nodes, Noted, Origin};
use crate::{Build, Choice, Kw, Walk, rule, tokens};

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) enum ExprKind {
    /// A name.
    Name(exprs::Named),
    /// `none`: the value that stands for no value, and the type of it.
    None,
    /// `true` or `false`.
    Truth(Truth),
    /// A number, with its unit.
    Number(Num),
    /// A text, with its holes.
    Text(TextNode),
    /// `[a, b]` or `{a, b}`: a list or a set. `{}` is the empty set (or empty map by context).
    Collection(exprs::Collection),
    /// `{ k: v, ... }`: a non-empty map literal.
    Map(exprs::Map),
    /// `(a, b, ...)`: a tuple of two or more values or types.
    Tuple(exprs::Tuple),
    /// `(T where P)`: the values of `of` that `pred` holds of.
    Refine(exprs::Refine),
    /// `x.f`.
    Field(exprs::Field),
    /// `t.0`: positional projection on a tuple.
    TupleIndex(exprs::TupleIndex),
    /// `x'`: the value after the step.
    Prime(exprs::Prime),
    /// `T?`: the type, or none.
    Optional(exprs::Optional),
    /// `T[A, B]`: type arguments given to a type or a function.
    Apply(exprs::Apply),
    /// `f(a, b)`.
    Call(exprs::Call),
    /// `r { f = v }`: a value built from its fields.
    Build(Construct<BuildHead>),
    /// A prefix operator of the table and its operand.
    Prefix(exprs::Prefix),
    /// `◇≤ d · P`: `of` holds within the duration `bound`.
    Within(exprs::Within),
    /// An infix operator of the table between its operands.
    Infix(exprs::Infix),
    /// `e is p`: whether the pattern matches the value.
    Is(exprs::IsTest),
    /// A quantifier over the members of a set, with its body.
    Binder(BinderExpr),
    /// The member of a set that is least or greatest by its keys.
    Keyed(ExtremeBy),
    /// The body for each member of a set, in the order of its keys.
    Ordered(EachBy),
    /// `the x ∈ S where P`: the one member of a set that a condition holds of.
    The(TheOne),
    /// A choice between values by cases.
    Match(MatchExpr),
}

/// An expression. A type is one too. Another crate reads it through its
/// handle's folds, [`ExprFold`](crate::ExprFold) and, as a type,
/// [`TypeFold`](crate::TypeFold).
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct Expr(pub(crate) ExprKind);

pub(crate) mod exprs {
    //! The forms of an expression that hold more than one part, read and
    //! built in fair-syntax alone.

    use fair_base::Name;
    use fair_lang_base::{Diagnosed, Id};

    use super::{CollectionKind, Expr};
    use crate::member::Member;
    use crate::ops::{InfixOp, PrefixOp};
    use crate::pattern::Pat;
    use crate::store::Store;
    use crate::tree::Many;
    use crate::{Build, Walk};

    /// A name referred to.
    pub(crate) type Named = Id<Name>;

    /// `[a, b]` or `{a, b}`.
    #[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Collection {
        /// A list or a set.
        pub(crate) kind: CollectionKind,
        /// The members, in order.
        pub(crate) items: Vec<Id<Expr>>,
    }

    /// `{ k: v, ... }`: a non-empty map literal.
    #[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Map {
        /// Key-value entries, in written order.
        pub(crate) entries: Vec<super::MapEntry>,
    }

    /// `(a, b, ...)`: a tuple of two or more expressions or types.
    #[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Tuple {
        /// The elements, in order (always at least two).
        pub(crate) items: Vec<Id<Expr>>,
    }

    /// `(T where P)`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Refine {
        /// What is refined.
        pub(crate) of: Id<Expr>,
        /// What holds of each value.
        pub(crate) pred: Id<Expr>,
    }

    /// `x.f`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Field {
        /// What the member is read of.
        pub(crate) of: Id<Expr>,
        /// The member.
        pub(crate) name: Id<Member>,
    }

    /// `t.0`: positional tuple element projection.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct TupleIndex {
        /// What the element is read of.
        pub(crate) of: Id<Expr>,
        /// Zero-based element index.
        pub(crate) index: usize,
    }

    /// `x'`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Prime(pub(crate) Id<Expr>);

    /// `T?`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Optional(pub(crate) Id<Expr>);

    /// `T[A, B]`.
    #[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Apply {
        /// What takes the arguments.
        pub(crate) head: Id<Expr>,
        /// The types given.
        pub(crate) types: Many<Id<Expr>>,
    }

    /// `f(a, b)`.
    #[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Call {
        /// What is called.
        pub(crate) callee: Id<Expr>,
        /// The arguments, by place.
        pub(crate) args: Vec<Id<Expr>>,
    }

    /// A prefix operator of the table and its operand.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Prefix {
        /// The operator.
        pub(crate) op: PrefixOp,
        /// The operand.
        pub(crate) of: Id<Expr>,
    }

    /// `◇≤ d · P`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Within {
        /// The duration.
        pub(crate) bound: Id<Expr>,
        /// What holds within it.
        pub(crate) of: Id<Expr>,
    }

    /// An infix operator of the table between its operands.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct Infix {
        /// The left operand.
        pub(crate) left: Id<Expr>,
        /// The operator.
        pub(crate) op: InfixOp,
        /// The right operand.
        pub(crate) right: Id<Expr>,
    }

    /// `e is p`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
    pub(crate) struct IsTest {
        /// The value.
        pub(crate) subject: Id<Expr>,
        /// The pattern.
        pub(crate) pat: Id<Pat>,
    }

    /// `∈ S` bounding a hole.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
    #[build(store = Store)]
    pub(crate) struct Among(pub(crate) Id<Expr>);

    /// `where P` bounding a hole.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
    #[build(store = Store)]
    pub(crate) struct Where(pub(crate) Id<Expr>);
}

/// One `key: value` entry inside a map literal `{ k: v, ... }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct MapEntry {
    /// Entry key expression.
    pub(crate) key: Id<Expr>,
    /// Entry value expression.
    pub(crate) value: Id<Expr>,
}

type MapTail = (Id<Expr>, Vec<(Id<Expr>, Id<Expr>)>);

/// What follows the first expression inside `{ ... }`: a map entry tail (`: v, ...`)
/// or additional set elements (`, e, ...`).
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = BraceTailShape)]
pub(crate) enum BraceTail {
    #[arm(mark(Punct::Colon)
        .before(expr())
        .then(comma().before(expr().skip(mark(Punct::Colon)).then(expr())).rep()))]
    Map(MapTail),
    #[arm(comma().before(expr()).some())]
    SetMore(Many<Id<Expr>>),
}

/// Items between `{` and `}`: empty or set elements, or non-empty map entries.
#[derive(Clone, Walk)]
pub(crate) enum BraceItems {
    Set(Vec<Id<Expr>>),
    Map(Vec<MapEntry>),
}

/// Shape of one `key: value` entry for list printing.
struct MapEntryShape;

impl crate::Shape for MapEntryShape {
    type Out = MapEntry;

    fn start<R: crate::Starts>(&self, rules: &mut R) -> crate::Start {
        expr().start(rules)
    }

    fn gram(&self, rules: &mut crate::Rules) -> crate::Gram {
        expr().skip(mark(Punct::Colon)).then(expr()).gram(rules)
    }
}

impl crate::Write<Store> for MapEntryShape {
    fn write(&self, entry: &MapEntry, out: &mut crate::Printer<'_, Store>) {
        expr().write(&entry.key, out);
        mark(Punct::Colon).write(&(), out);
        expr().write(&entry.value, out);
    }
}

/// Left-factored body inside `{ ... }` so sets (`{ a, b }`) and maps (`{ k: v }`)
/// share `{` with zero grammar conflicts and identical comma-list formatting.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BracesBody;

impl crate::Shape for BracesBody {
    type Out = BraceItems;

    fn start<R: crate::Starts>(&self, rules: &mut R) -> crate::Start {
        expr().then(BraceTailShape.opt()).opt().start(rules)
    }

    fn gram(&self, rules: &mut crate::Rules) -> crate::Gram {
        expr().then(BraceTailShape.opt()).opt().gram(rules)
    }
}

impl crate::ShapeRead<Store> for BracesBody {
    fn read(
        &self,
        cur: &mut crate::Cursor<'_, Store>,
    ) -> Result<BraceItems, fair_lang_base::Reported> {
        let item = expr();
        if !cur.starts(&item) {
            return Ok(BraceItems::Set(Vec::new()));
        }
        let first = item.read(cur)?;
        let colon = mark(Punct::Colon);
        let sep = comma();
        if cur.starts(&colon) {
            colon.read(cur)?;
            let first_val = item.read(cur)?;
            let mut entries = vec![MapEntry {
                key: first,
                value: first_val,
            }];
            while cur.starts(&sep) {
                sep.read(cur)?;
                let key = item.read(cur)?;
                colon.read(cur)?;
                let value = item.read(cur)?;
                entries.push(MapEntry { key, value });
            }
            Ok(BraceItems::Map(entries))
        } else {
            let mut items = vec![first];
            while cur.starts(&sep) {
                sep.read(cur)?;
                items.push(item.read(cur)?);
            }
            Ok(BraceItems::Set(items))
        }
    }
}

impl crate::Write<Store> for BracesBody {
    fn write(&self, value: &BraceItems, out: &mut crate::Printer<'_, Store>) {
        match value {
            BraceItems::Set(items) => out.list(|out| comma().between(&expr(), items, out)),
            BraceItems::Map(entries) => {
                out.list(|out| comma().between(&MapEntryShape, entries, out));
            }
        }
    }
}

/// A list or a set: the one type of it, which the expression and the type
/// tree both hold.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum CollectionKind {
    /// A list, which fair-elab builds for `list[T]`.
    List,
    /// A set, which fair-elab builds for `set[T]`.
    Set,
}

impl CollectionKind {
    /// Whether this collection is a set rather than a list.
    #[must_use]
    pub const fn is_set(self) -> bool {
        matches!(self, CollectionKind::Set)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) enum Built {
    /// `_`: the record asked where the value stands.
    Asked,
    /// The record, variant or template named, or a value of it to change.
    Named(Id<Expr>),
}

/// What a constructed value is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) struct BuildHead(pub(crate) Built);

/// A field given its value in a constructed value: `held = 0`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) struct Given {
    /// The field.
    pub(crate) name: Id<Member>,
    /// Its value.
    pub(crate) value: Id<Expr>,
}

/// A head and the items given to it: a constructed value `r { f = v }`,
/// an attribute `via r { f = v }` and a value line's record and fields.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Construct<H> {
    /// What the items are given to.
    pub(crate) head: H,
    /// The items, in the order written. With none, an attribute is
    /// written as its record alone.
    pub(crate) items: Vec<Noted<Item>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) enum ItemIs {
    /// A field given its value.
    Field(Given),
    /// `held`: the field of that name, given the value the name has where
    /// the value is built. It is a name a scope resolves.
    Pun(Id<Name>),
    /// `...e`: every field of a record value.
    Spread(Id<Expr>),
    /// `@f`: the field bound to a local of its name, as a pattern's field
    /// binds it. It reads only where the construction is an event pattern.
    Bound(Id<Name>),
}

/// One item between the braces of a constructed value.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Item(pub(crate) ItemIs);

/// An item as it is written: its first word says a field or a name
/// only with what follows it.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = ItemShape)]
pub(crate) enum ItemParts {
    #[arm(Terminal(NameLex)
        .placed()
        .then(mark(Punct::Eq).before(expr()).opt()))]
    Named(((Name, Origin), Option<Id<Expr>>)),
    #[arm(keyword()
        .placed()
        .then(mark(Punct::Eq).before(expr())))]
    Worded(((Name, Origin), Id<Expr>)),
    #[arm(mark(Punct::Spread).before(expr()))]
    Spread(Id<Expr>),
    #[arm(bind())]
    Bound(Id<Name>),
}

impl Build<Store, ItemParts> for Item {
    fn build(parts: ItemParts, _: Origin, store: &mut Store) -> Item {
        Item(match parts {
            ItemParts::Named(((name, at), None)) => ItemIs::Pun(store.nodes_mut().alloc(name, at)),
            ItemParts::Named(((name, at), Some(value)))
            | ItemParts::Worded(((name, at), value)) => {
                let name = store.nodes_mut().alloc(Member::new(name), at);
                ItemIs::Field(Given { name, value })
            }
            ItemParts::Spread(of) => ItemIs::Spread(of),
            ItemParts::Bound(name) => ItemIs::Bound(name),
        })
    }

    fn pieces(&self, store: &Store) -> ItemParts {
        match &self.0 {
            ItemIs::Pun(id) => {
                let names: &Nodes<Name> = store.nodes();
                ItemParts::Named(((names.get(*id).clone(), names.origin(*id)), None))
            }
            ItemIs::Field(given) => {
                let members: &Nodes<Member> = store.nodes();
                let mut field = FieldParts {
                    at: members.origin(given.name),
                    value: given.value,
                };
                MemberWord::of(members.get(given.name).name()).visit(&mut field)
            }
            ItemIs::Spread(of) => ItemParts::Spread(*of),
            ItemIs::Bound(name) => ItemParts::Bound(*name),
        }
    }
}

/// The parts of a field given, by how its member is written: a name may
/// be punned, and a keyword's word is always given its value.
struct FieldParts {
    at: Origin,
    value: Id<Expr>,
}

impl MemberWordReading for FieldParts {
    type Out = ItemParts;
}

impl OnMemberWord<PlainMember> for FieldParts {
    fn on_member_word(&mut self, member: &PlainMember) -> ItemParts {
        ItemParts::Named(((member.0.clone(), self.at), Some(self.value)))
    }
}

impl OnMemberWord<WordMember> for FieldParts {
    fn on_member_word(&mut self, member: &WordMember) -> ItemParts {
        ItemParts::Worded(((member.0.clone(), self.at), self.value))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
enum Quantifier {
    /// A quantifier that has no order to key by.
    Unkeyed(SimpleQuant),
    /// `each`: the body's values.
    Each,
    /// `min` or `max`: the least or greatest body, or the member least or
    /// greatest by its keys.
    Extreme(Extreme),
}

/// What a binder says of the members it ranges over.
#[derive(Clone, Copy, Debug, Diagnosed, Leaf)]
pub struct Quant(Quantifier);

// By hand, so no value of it is a pattern.
impl PartialEq for Quant {
    fn eq(&self, other: &Quant) -> bool {
        self.0 == other.0
    }
}

impl Eq for Quant {}

impl std::hash::Hash for Quant {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// The end of an order a keyed binder asks: `min` or `max`.
#[derive(Clone, Copy, Debug)]
pub struct Extremum(Extreme);

impl Extremum {
    pub(crate) const fn of(which: Extreme) -> Extremum {
        Extremum(which)
    }

    /// What `with` makes of the end: its `least` or its `greatest`.
    pub fn fold<F: QuantFold + ?Sized>(self, with: &mut F) -> F::Out {
        match self.0 {
            Extreme::Min => with.least(),
            Extreme::Max => with.greatest(),
        }
    }
}

/// What a reader makes of each quantifier, one method per quantifier.
pub trait QuantFold {
    /// What the reader makes.
    type Out;
    /// `∀`: the body holds of every member.
    fn every(&mut self) -> Self::Out;
    /// `∃`: the body holds of some member.
    fn some(&mut self) -> Self::Out;
    /// `count`: how many the body holds of.
    fn count(&mut self) -> Self::Out;
    /// `sum`: the total of the body's numbers.
    fn sum(&mut self) -> Self::Out;
    /// `each`: the set of the body's values.
    fn each(&mut self) -> Self::Out;
    /// `min`: the least.
    fn least(&mut self) -> Self::Out;
    /// `max`: the greatest.
    fn greatest(&mut self) -> Self::Out;
}

impl Quant {
    /// `∀`, which a made rule's claim builds.
    pub(crate) const ALL: Quant = Quant(Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::All))));

    /// What `with` makes of the quantifier.
    pub fn fold<F: QuantFold + ?Sized>(self, with: &mut F) -> F::Out {
        match self.0 {
            Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::All))) => with.every(),
            Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::Any))) => with.some(),
            Quantifier::Unkeyed(SimpleQuant::Count) => with.count(),
            Quantifier::Unkeyed(SimpleQuant::Sum) => with.sum(),
            Quantifier::Each => with.each(),
            Quantifier::Extreme(Extreme::Min) => with.least(),
            Quantifier::Extreme(Extreme::Max) => with.greatest(),
        }
    }

    /// `min` or `max` of a body.
    #[must_use]
    pub(crate) const fn extreme(of: Extreme) -> Quant {
        Quant(Quantifier::Extreme(of))
    }

    /// The quantifier that says the other of `∀` and `∃`, or of `min` and
    /// `max`.
    pub(crate) const fn other(self) -> Option<Quant> {
        let other = match self.0 {
            Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::All))) => {
                Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::Any)))
            }
            Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::Any))) => {
                Quantifier::Unkeyed(SimpleQuant::Test(Test(Tested::All)))
            }
            Quantifier::Extreme(Extreme::Min) => Quantifier::Extreme(Extreme::Max),
            Quantifier::Extreme(Extreme::Max) => Quantifier::Extreme(Extreme::Min),
            Quantifier::Unkeyed(SimpleQuant::Count | SimpleQuant::Sum) | Quantifier::Each => {
                return None;
            }
        };
        Some(Quant(other))
    }

    /// The token that spells it.
    pub(crate) fn lit(self) -> Lit {
        match self.0 {
            Quantifier::Unkeyed(unkeyed) => unkeyed.lit(),
            Quantifier::Each => word(Kw::Each),
            Quantifier::Extreme(which) => which.lit(),
        }
    }
}

impl crate::Spelling for Quant {
    fn spelling(self) -> &'static str {
        self.lit().spelling()
    }
}

/// A quantifier that has no order to key by: the grammar's alone.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub(crate) enum SimpleQuant {
    /// Whether the body holds of every member or of some.
    Test(Test),
    /// `count`: how many the body holds of.
    Count,
    /// `sum`: the total of the body's numbers.
    Sum,
}

tokens! {
    impl SimpleQuant {
        [Test(Test(Tested::All))] = Punct(Forall),
        [Test(Test(Tested::Any))] = Punct(Exists),
        [Count] = Kw(Count),
        [Sum] = Kw(Sum),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Is, Leaf)]
#[is(on = Test)]
pub(crate) enum Tested {
    /// `∀`: of every one.
    #[is(built = "pub(crate)")]
    All,
    /// `∃`: of some one.
    #[is(built = "pub(crate)")]
    Any,
}

/// Whether a truth holds of every member or of some.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct Test(pub(crate) Tested);

tokens! {
    /// Which end of an order is asked.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub(crate) enum Extreme {
        /// `min`: the least.
        Min = Kw(Min),
        /// `max`: the greatest.
        Max = Kw(Max),
    }
}

tokens! {
    /// `desc`: a key orders greatest first.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
    pub(crate) enum Desc {
        /// `desc`.
        Desc = Kw(Desc),
    }
}

/// One key the members of a set are ordered by: `by k desc`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Key {
    /// The key's value for a member.
    pub(crate) of: Id<Expr>,
    /// Whether the greatest comes first.
    pub(crate) desc: Option<Desc>,
}

rule! {
    /// One key the members of a set are ordered by.
    pub(crate) KeyRule in Store = "KEY": Key => word(Kw::By)
        .before(Hole::<PostRule>::new())
        .then(Desc::any().opt())
        .is::<Key>()
}

/// The members a binder ranges over: `x, y ∈ S where P`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Ranged {
    /// The names bound to a member, each a name written.
    pub(crate) vars: Many<Id<Name>>,
    /// The set or the type ranged over.
    pub(crate) set: Id<Expr>,
    /// The condition a member meets to count.
    pub(crate) filter: Option<Id<Expr>>,
}

rule! {
    /// The members a binder ranges over.
    pub(crate) RangedRule in Store = "RANGED": Ranged => Ident
        .sep(comma())
        .skip(mark(Punct::In))
        .then(range())
        .then(word(Kw::Where).before(Hole::<ImplRule>::new()).turn().opt())
        .is::<Ranged>()
}

/// The one member of a set that a condition holds of, after `the`: `x ∈ S where P`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct TheOne {
    /// The name bound to a member.
    pub(crate) var: Id<Name>,
    /// The set or the type it is of.
    pub(crate) set: Id<Expr>,
    /// The condition.
    pub(crate) filter: Id<Expr>,
}

rule! {
    /// The one member a condition holds of. Its `where` is always written, since one that
    /// follows it may be another's.
    pub(crate) TheOneRule in Store = "ONE": TheOne => Ident
        .skip(mark(Punct::In))
        .then(range())
        .then(word(Kw::Where).before(Hole::<ImplRule>::new()).turn())
        .is::<TheOne>()
}

/// A quantifier over the members of a set: `∀ x ∈ S where P · E`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct BinderExpr {
    /// What it says of the members.
    pub(crate) quant: Quant,
    /// The members ranged over.
    pub(crate) over: Ranged,
    /// What is said of each member.
    pub(crate) body: Id<Expr>,
}

/// A binder of a quantifier that takes no keys, as it is read.
#[derive(Clone, Build, Walk)]
#[build(store = Store)]
pub(crate) struct UnkeyedBinder {
    quant: SimpleQuant,
    over: Ranged,
    body: Id<Expr>,
}

/// The member least or greatest by its keys: `min x ∈ S by k1 by k2`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct ExtremeBy {
    /// Which end of the order.
    pub(crate) which: Extreme,
    /// The members ranged over.
    pub(crate) over: Ranged,
    /// The keys the members are ordered by, in turn.
    pub(crate) keys: Many<Key>,
}

/// The body for each member of a set, in the order of its keys: `each x ∈ S by k1 by k2 · E`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct EachBy {
    /// The members ranged over.
    pub(crate) over: Ranged,
    /// The keys the members are ordered by, in turn.
    pub(crate) keys: Many<Key>,
    /// What is listed for each member.
    pub(crate) body: Id<Expr>,
}

/// What follows the members `min` or `max` ranges over.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = ExtremeBodyShape)]
pub(crate) enum ExtremeBody {
    #[arm(mark(Punct::Dot).before(expr()).turn())]
    Gives(Id<Expr>),
    #[arm(key().turn().some())]
    By(Many<Key>),
}

/// A binder as it is written: only `each`, `min` and `max` take keys.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = BinderShape)]
pub(crate) enum BinderForm {
    #[arm(SimpleQuant::any()
        .then(ranged())
        .then(mark(Punct::Dot).before(expr()).turn())
        .is::<UnkeyedBinder>())]
    Plain(UnkeyedBinder),
    #[arm(word(Kw::Each)
        .before(ranged())
        .then(key().turn().some().opt())
        .then(mark(Punct::Dot).before(expr()).turn()))]
    Each(((Ranged, Option<Many<Key>>), Id<Expr>)),
    #[arm(Extreme::any()
        .then(ranged())
        .then(ExtremeBodyShape))]
    Extreme(((Extreme, Ranged), ExtremeBody)),
    #[arm(word(Kw::The).before(Hole::<TheOneRule>::new()))]
    The(TheOne),
}

/// A choice between values: `match E | p → a | q → b`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct MatchExpr {
    /// The value matched.
    pub(crate) subject: Id<Expr>,
    /// The cases, tried in order.
    pub(crate) arms: Many<Case>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = HoleBoundShape, on = HoleBound)]
pub(crate) enum Bounding {
    /// `∈ S`: a member of a set or a value of a type.
    #[arm(mark(Punct::In).before(range()).is::<exprs::Among>())]
    In(exprs::Among),
    /// `where P`: a value `P` holds of.
    #[arm(word(Kw::Where).before(Hole::<ImplRule>::new()).is::<exprs::Where>())]
    Where(exprs::Where),
}

/// What bounds the values a hole may take.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct HoleBound(pub(crate) Bounding);

/// `?`: a value the design has not decided.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct ValueHole {
    /// What bounds the value.
    pub(crate) bound: Option<HoleBound>,
    /// The value the code uses until the hole is decided.
    pub(crate) interim: Option<Id<Expr>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = ValueShape, on = ValueExpr)]
pub(crate) enum Valued {
    /// A value not yet decided.
    #[arm(Hole::<HoleRule>::new())]
    Hole(ValueHole),
    /// An expression.
    #[arm(expr())]
    Expr(Id<Expr>),
}

/// What a declaration gives where it takes a value: a hole stands
/// there whole, never inside an expression.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct ValueExpr(pub(crate) Valued);

// The grammar's own pieces, which the tree does not hold.

/// An expression node as the grammar writes it: the rule it stands at,
/// with the pieces that rule writes it from. [`Expr::tier`] is the one map
/// from a node to it and [`Tier::node`] the one map back, both made by
/// `tiers!` from one list, so a form is named there and nowhere else.
pub(crate) enum Tier {
    /// A form that runs to the end of the expression: `EXPR`.
    Loose(LooseForm),
    /// An infix operator of the table, at its level.
    Infix(Id<Expr>, InfixOp, Id<Expr>),
    /// A prefix operator of the table, at its level.
    Prefix(PrefixOp, Id<Expr>),
    /// `e is p`, at `CMP`.
    Is(Id<Expr>, Id<Pat>),
    /// A postfix form and what it follows: `POST`.
    Post(Id<Expr>, Suffix),
    /// An operand: `PRIM`.
    Prim(Prim),
}

/// Writes [`Expr::tier`] and [`Tier::node`] from pairs of a node's pattern
/// and its tier's pattern, each read both ways. A form that is not one
/// pattern each way adds an arm to each direction after `;`.
macro_rules! tiers {
    (
        $( ($($node:tt)*) <=> ($($tier:tt)*), )*
        ; tier: $( ($($from:tt)*) => ($($to:tt)*), )*
        ; node: $( ($($back:tt)*) => ($($made:tt)*), )*
        ; alloc($at:ident, $store:ident): $( ($($aback:tt)*) => ($($amade:tt)*), )*
    ) => {
        impl Expr {
            /// The rule the node stands at, with the pieces that rule
            /// writes it from.
            pub(crate) fn tier(&self) -> Tier {
                match self.clone() {
                    $( $($node)* => $($tier)*, )*
                    $( $($from)* => $($to)*, )*
                }
            }
        }

        impl Tier {
            /// The node the pieces make, kept in `store` with `at`. A group
            /// is the node it holds.
            fn node(self, $at: Origin, $store: &mut Store) -> Id<Expr> {
                let node = match self {
                    $( $($tier)* => $($node)*, )*
                    $( $($back)* => $($made)*, )*
                    $( $($aback)* => $($amade)*, )*
                };
                $store.nodes_mut().alloc(node, $at)
            }
        }
    };
}

tiers! {
    (Expr(ExprKind::Name(name))) <=> (Tier::Prim(Prim::Type(TypePrim::Name(name)))),
    (Expr(ExprKind::None)) <=> (Tier::Prim(Prim::Type(TypePrim::None(())))),
    (Expr(ExprKind::Refine(exprs::Refine { of, pred }))) <=> (Tier::Prim(Prim::Type(TypePrim::Paren(ParenItems::Refine(of, pred))))),
    (Expr(ExprKind::Tuple(exprs::Tuple { items }))) <=> (Tier::Prim(Prim::Type(TypePrim::Paren(ParenItems::Tuple(items))))),
    (Expr(ExprKind::Truth(truth))) <=> (Tier::Prim(Prim::Truth(truth))),
    (Expr(ExprKind::Number(number))) <=> (Tier::Prim(Prim::Number(number))),
    (Expr(ExprKind::Text(text))) <=> (Tier::Prim(Prim::Text(text))),
    (Expr(ExprKind::Build(Construct { head: BuildHead(Built::Asked), items }))) <=> (Tier::Prim(Prim::Asked(items))),
    (Expr(ExprKind::Field(exprs::Field { of, name }))) <=> (Tier::Post(of, Suffix::Dot(DotTail::Field(name)))),
    (Expr(ExprKind::Apply(exprs::Apply { head, types }))) <=> (Tier::Post(head, Suffix::Apply(types))),
    (Expr(ExprKind::Optional(exprs::Optional(of)))) <=> (Tier::Post(of, Suffix::Optional(()))),
    (Expr(ExprKind::Prime(exprs::Prime(of)))) <=> (Tier::Post(of, Suffix::Prime(()))),
    (Expr(ExprKind::Call(exprs::Call { callee, args }))) <=> (Tier::Post(callee, Suffix::Call(args))),
    (Expr(ExprKind::Build(Construct { head: BuildHead(Built::Named(head)), items }))) <=> (Tier::Post(head, Suffix::Build(items))),
    (Expr(ExprKind::Prefix(exprs::Prefix { op, of }))) <=> (Tier::Prefix(op, of)),
    (Expr(ExprKind::Infix(exprs::Infix { left, op, right }))) <=> (Tier::Infix(left, op, right)),
    (Expr(ExprKind::Is(exprs::IsTest { subject, pat }))) <=> (Tier::Is(subject, pat)),
    (Expr(ExprKind::Within(exprs::Within { bound, of }))) <=> (Tier::Loose(LooseForm::Within((bound, of)))),
    (Expr(ExprKind::Match(form))) <=> (Tier::Loose(LooseForm::Match(form))),
    (Expr(ExprKind::Keyed(ExtremeBy { which, over, keys }))) <=> (Tier::Loose(LooseForm::Binder(BinderForm::Extreme(((which, over), ExtremeBody::By(keys)))))),
    (Expr(ExprKind::The(one))) <=> (Tier::Loose(LooseForm::Binder(BinderForm::The(one)))),
    // Only `each`, `min` and `max` are written before their keys, so a binder
    // of one takes the arm that may take keys.
    ; tier:
    (Expr(ExprKind::Collection(exprs::Collection { kind, items }))) => (match kind {
        CollectionKind::Set => Tier::Prim(Prim::Braces(BraceItems::Set(items))),
        CollectionKind::List => Tier::Prim(Prim::List(items)),
    }),
    (Expr(ExprKind::Map(exprs::Map { entries }))) => (Tier::Prim(Prim::Braces(BraceItems::Map(entries)))),
    (Expr(ExprKind::TupleIndex(exprs::TupleIndex { of, index }))) => (Tier::Post(of, Suffix::Dot(DotTail::Index(IndexChain::One(index))))),
    (Expr(ExprKind::Binder(BinderExpr { quant, over, body }))) => (Tier::Loose(LooseForm::Binder(match quant.0 {
        Quantifier::Unkeyed(quant) => BinderForm::Plain(UnkeyedBinder { quant, over, body }),
        Quantifier::Each => BinderForm::Each(((over, None), body)),
        Quantifier::Extreme(which) => BinderForm::Extreme(((which, over), ExtremeBody::Gives(body))),
    }))),
    (Expr(ExprKind::Ordered(EachBy { over, keys, body }))) => (Tier::Loose(LooseForm::Binder(BinderForm::Each(((over, Some(keys)), body))))),
    ; node:
    (Tier::Prim(Prim::List(items))) => (Expr(ExprKind::Collection(exprs::Collection { kind: CollectionKind::List, items }))),
    (Tier::Prim(Prim::Braces(BraceItems::Set(items)))) => (Expr(ExprKind::Collection(exprs::Collection { kind: CollectionKind::Set, items }))),
    (Tier::Prim(Prim::Braces(BraceItems::Map(entries)))) => (Expr(ExprKind::Map(exprs::Map { entries }))),
    (Tier::Post(of, Suffix::Dot(DotTail::Index(IndexChain::One(index))))) => (Expr(ExprKind::TupleIndex(exprs::TupleIndex { of, index }))),
    (Tier::Loose(LooseForm::Binder(BinderForm::Plain(UnkeyedBinder { quant, over, body }))))
        => (Expr(ExprKind::Binder(BinderExpr { quant: Quant(Quantifier::Unkeyed(quant)), over, body }))),
    (Tier::Loose(LooseForm::Binder(BinderForm::Each(((over, None), body)))))
        => (Expr(ExprKind::Binder(BinderExpr { quant: Quant(Quantifier::Each), over, body }))),
    (Tier::Loose(LooseForm::Binder(BinderForm::Each(((over, Some(keys)), body)))))
        => (Expr(ExprKind::Ordered(EachBy { over, keys, body }))),
    (Tier::Loose(LooseForm::Binder(BinderForm::Extreme(((which, over), ExtremeBody::Gives(body))))))
        => (Expr(ExprKind::Binder(BinderExpr { quant: Quant::extreme(which), over, body }))),
    (Tier::Prim(Prim::Type(TypePrim::Paren(ParenItems::Group(of))))) => (return of),
    ; alloc(at, store):
    (Tier::Post(of, Suffix::Dot(DotTail::Index(IndexChain::Two(first, second))))) => ({
        let inner = store
            .nodes_mut()
            .alloc(Expr(ExprKind::TupleIndex(exprs::TupleIndex { of, index: first })), at);
        Expr(ExprKind::TupleIndex(exprs::TupleIndex {
            of: inner,
            index: second,
        }))
    }),
}

/// What follows the first expression inside `( ... )`: a `where` refinement
/// or additional tuple elements (`, e, ...`).
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = ParenTailShape)]
pub(crate) enum ParenTail {
    #[arm(word(Kw::Where).before(expr()))]
    Refine(Id<Expr>),
    #[arm(comma().before(expr()).some())]
    TupleMore(Many<Id<Expr>>),
}

/// What stands between parentheses: a grouped expression `(e)`, a refinement `(e where p)`,
/// or a tuple of two or more elements `(a, b, ...)`.
#[derive(Clone, Walk)]
pub(crate) enum ParenItems {
    Group(Id<Expr>),
    Refine(Id<Expr>, Id<Expr>),
    Tuple(Vec<Id<Expr>>),
}

/// Left-factored body inside `( ... )` so grouped expressions, refinements, and tuples share `(`
/// with zero grammar conflicts and comma-list formatting.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParenBody;

impl crate::Shape for ParenBody {
    type Out = ParenItems;

    fn start<R: crate::Starts>(&self, rules: &mut R) -> crate::Start {
        expr().then(ParenTailShape.opt()).start(rules)
    }

    fn gram(&self, rules: &mut crate::Rules) -> crate::Gram {
        expr().then(ParenTailShape.opt()).gram(rules)
    }
}

impl crate::ShapeRead<Store> for ParenBody {
    fn read(
        &self,
        cur: &mut crate::Cursor<'_, Store>,
    ) -> Result<ParenItems, fair_lang_base::Reported> {
        let item = expr();
        let first = item.read(cur)?;
        let where_kw = word(Kw::Where);
        let sep = comma();
        if cur.starts(&where_kw) {
            where_kw.read(cur)?;
            let pred = item.read(cur)?;
            Ok(ParenItems::Refine(first, pred))
        } else if cur.starts(&sep) {
            let mut items = vec![first];
            while cur.starts(&sep) {
                sep.read(cur)?;
                items.push(item.read(cur)?);
            }
            Ok(ParenItems::Tuple(items))
        } else {
            Ok(ParenItems::Group(first))
        }
    }
}

impl crate::Write<Store> for ParenBody {
    fn write(&self, value: &ParenItems, out: &mut crate::Printer<'_, Store>) {
        match value {
            ParenItems::Group(of) => expr().write(of, out),
            ParenItems::Refine(of, pred) => {
                expr().write(of, out);
                word(Kw::Where).write(&(), out);
                expr().write(pred, out);
            }
            ParenItems::Tuple(items) => out.list(|out| comma().between(&expr(), items, out)),
        }
    }
}

/// A type with an optional trailing `where` predicate (without outer parentheses), for `TYPEW`.
#[derive(Clone, Build, Walk)]
#[build(store = Store)]
pub(crate) struct RefineWhere {
    of: Id<Expr>,
    pred: Option<Id<Expr>>,
}

impl Build<Store, RefineWhere> for Id<Expr> {
    fn build(item: RefineWhere, at: Origin, store: &mut Store) -> Id<Expr> {
        match item.pred {
            Some(pred) => Tier::Prim(Prim::Type(TypePrim::Paren(ParenItems::Refine(
                item.of, pred,
            ))))
            .node(at, store),
            None => item.of,
        }
    }

    fn pieces(&self, store: &Store) -> RefineWhere {
        if let Tier::Prim(Prim::Type(TypePrim::Paren(ParenItems::Refine(of, pred)))) =
            tier(*self, store)
        {
            RefineWhere {
                of,
                pred: Some(pred),
            }
        } else {
            RefineWhere {
                of: *self,
                pred: None,
            }
        }
    }
}

/// The tier of the node `id`.
fn tier(id: Id<Expr>, store: &Store) -> Tier {
    store.nodes().get(id).tier()
}

/// The operands other than a name that stand where a type is asked.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = NonNameTypePrimShape)]
pub(crate) enum NonNameTypePrim {
    #[arm(word(Kw::None))]
    None(()),
    #[arm(mark(Punct::LParen).before(ParenBody).skip(mark(Punct::RParen)))]
    Paren(ParenItems),
}

/// Non-empty postfix suffixes followed by optional meets and unions.
pub(crate) type TypeSuffixTail = ((Many<TypeSuffix>, Vec<Met>), Vec<Id<Expr>>);

/// Non-empty postfix forms, meets, and unions after the leading operand of a type.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = TypeTailShape)]
pub(crate) enum TypeTailSome {
    #[arm(TypeSuffixShape
        .some()
        .then(mark(Punct::Inter).before(Hole::<TypeArmRule>::new().is::<Met>()).rep())
        .then(mark(Punct::Union).before(Hole::<TypeMeetRule>::new()).turn().rep()))]
    Suffix(TypeSuffixTail),
    #[arm(mark(Punct::Inter)
        .before(Hole::<TypeArmRule>::new().is::<Met>())
        .some()
        .then(mark(Punct::Union).before(Hole::<TypeMeetRule>::new()).turn().rep()))]
    Meet((Many<Met>, Vec<Id<Expr>>)),
    #[arm(mark(Punct::Union).before(Hole::<TypeMeetRule>::new()).turn().some())]
    Union(Many<Id<Expr>>),
}

impl TypeTailSome {
    pub(crate) fn into_tail(self) -> TypeTail {
        match self {
            TypeTailSome::Suffix(((suffixes, meets), unions)) => {
                ((suffixes.into_vec(), meets), unions)
            }
            TypeTailSome::Meet((meets, unions)) => ((Vec::new(), meets.into_vec()), unions),
            TypeTailSome::Union(unions) => ((Vec::new(), Vec::new()), unions.into_vec()),
        }
    }

    pub(crate) fn from_tail(((suffixes, meets), unions): TypeTail) -> Option<TypeTailSome> {
        if let Some(suffixes) = Many::from_vec(suffixes) {
            Some(TypeTailSome::Suffix(((suffixes, meets), unions)))
        } else if let Some(meets) = Many::from_vec(meets) {
            Some(TypeTailSome::Meet((meets, unions)))
        } else {
            Many::from_vec(unions).map(TypeTailSome::Union)
        }
    }
}

/// The postfix forms, meets, and unions after the leading operand of a type.
pub(crate) type TypeTail = ((Vec<TypeSuffix>, Vec<Met>), Vec<Id<Expr>>);

/// Builds a type expression from its leading operand and its trailing suffixes,
/// meets, and unions.
pub(crate) fn finish_type(
    head: TypePrim,
    ((suffixes, meets), unions): TypeTail,
    at: Origin,
    store: &mut Store,
) -> Id<Expr> {
    let mut expr = Tier::Prim(Prim::Type(head)).node(at, store);
    for suffix in suffixes {
        expr = Tier::Post(expr, Suffix::from_type(suffix)).node(at, store);
    }
    for Met(right) in meets {
        expr = Id::infix(expr, InfixOp::INTER, right, at, store);
    }
    for right in unions {
        expr = Id::infix(expr, InfixOp::UNION, right, at, store);
    }
    expr
}

/// Splits a type expression into its leading operand and trailing suffixes,
/// meets, and unions for round-trip printing.
pub(crate) fn peel_type(mut ty: Id<Expr>, store: &Store) -> (TypePrim, TypeTail) {
    let mut unions = Vec::new();
    while let Tier::Infix(left, op, right) = tier(ty, store)
        && op == InfixOp::UNION
    {
        unions.push(right);
        ty = left;
    }
    unions.reverse();
    let mut meets = Vec::new();
    while let Tier::Infix(left, op, right) = tier(ty, store)
        && op == InfixOp::INTER
    {
        meets.push(Met(right));
        ty = left;
    }
    meets.reverse();
    let mut suffixes = Vec::new();
    while let Tier::Post(of, suffix) = tier(ty, store)
        && let Some(suffix) = suffix.into_type()
    {
        suffixes.push(suffix);
        ty = of;
    }
    suffixes.reverse();
    let head = match tier(ty, store) {
        Tier::Prim(Prim::Type(prim)) => prim,
        _ => TypePrim::Paren(ParenItems::Group(ty)),
    };
    (head, ((suffixes, meets), unions))
}

impl NonNameTypePrim {
    pub(crate) fn into_prim(self) -> TypePrim {
        match self {
            NonNameTypePrim::None(()) => TypePrim::None(()),
            NonNameTypePrim::Paren(paren) => TypePrim::Paren(paren),
        }
    }
}

/// The operands that stand where a type is asked.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = TypePrimShape)]
pub(crate) enum TypePrim {
    #[arm(Ident)]
    Name(Id<Name>),
    #[arm(word(Kw::None))]
    None(()),
    #[arm(mark(Punct::LParen).before(ParenBody).skip(mark(Punct::RParen)))]
    Paren(ParenItems),
}

/// One or two chained tuple indices parsed from a single `NUMBER` token (`.0` or `.0.1`).
#[derive(Clone, Copy, Debug, Walk)]
pub(crate) enum IndexChain {
    One(usize),
    Two(usize, usize),
}

/// Number of decimal digits in `n` (for `n > 0`).
fn decimal_len(mut n: u128) -> u32 {
    let mut len = 0u32;
    while n > 0 {
        n /= 10;
        len += 1;
    }
    len
}

/// Parses a plain integer or `a.b` chained tuple index from a lexed number token (rejecting units,
/// exponents, and leading zeros like `0.01`).
fn parse_tuple_index(tok: &crate::token::Tok) -> Option<IndexChain> {
    let num = tok.as_number()?;
    if num.unit().is_some() || num.value().exponent().is_some() {
        return None;
    }
    let digits = num.value().digits();
    let places = num.value().places();
    if places == 0 {
        return usize::try_from(digits).ok().map(IndexChain::One);
    }
    let pow10 = 10u128.checked_pow(places)?;
    let first = digits / pow10;
    let second = digits % pow10;
    let valid_second =
        (second == 0 && places == 1) || (second > 0 && decimal_len(second) == places);
    if !valid_second {
        return None;
    }
    Some(IndexChain::Two(
        usize::try_from(first).ok()?,
        usize::try_from(second).ok()?,
    ))
}

/// Positional tuple index token after `.` (accepting `0` or chained `0.1`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TupleIndexTail;

impl crate::Shape for TupleIndexTail {
    type Out = IndexChain;

    fn start<R: crate::Starts>(&self, _: &mut R) -> crate::Start {
        crate::Start::token(crate::token::TokClass::open(
            crate::token::OpenClass::NUMBER,
        ))
    }

    fn gram(&self, _: &mut crate::Rules) -> crate::Gram {
        crate::Gram::Tok(crate::token::TokClass::open(
            crate::token::OpenClass::NUMBER,
        ))
    }
}

impl crate::ShapeRead<Store> for TupleIndexTail {
    fn read(
        &self,
        cur: &mut crate::Cursor<'_, Store>,
    ) -> Result<IndexChain, fair_lang_base::Reported> {
        cur.take_as(
            crate::token::TokClass::open(crate::token::OpenClass::NUMBER),
            parse_tuple_index,
        )
    }
}

impl crate::Write<Store> for TupleIndexTail {
    fn write(&self, value: &IndexChain, out: &mut crate::Printer<'_, Store>) {
        let class = crate::token::TokClass::open(crate::token::OpenClass::NUMBER);
        match *value {
            IndexChain::One(idx) => out.put(class, idx),
            IndexChain::Two(first, second) => out.put(class, format!("{first}.{second}")),
        }
    }
}

/// What follows `.` on a value expression: a named member or a positional tuple index.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = DotTailShape)]
pub(crate) enum DotTail {
    #[arm(member())]
    Field(Id<Member>),
    #[arm(TupleIndexTail)]
    Index(IndexChain),
}

/// The postfix forms that stand where a type is asked.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = TypeSuffixShape)]
pub(crate) enum TypeSuffix {
    #[arm(mark(Punct::Period).before(member()))]
    Field(Id<Member>),
    #[arm(mark(Punct::LBracket)
        .before(Hole::<TypeRule>::new().sep(comma()))
        .skip(mark(Punct::RBracket)))]
    Apply(Many<Id<Expr>>),
    #[arm(mark(Punct::Question))]
    Optional(()),
}

/// An operand: a name, a literal or a group.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = PrimShape)]
pub(crate) enum Prim {
    #[arm(TypePrimShape)]
    Type(TypePrim),
    #[arm(Terminal(NumberLex))]
    Number(Num),
    #[arm(Terminal(TextLex))]
    Text(TextNode),
    #[arm(Truth::any())]
    Truth(Truth),
    #[arm(mark(Punct::LBracket)
        .before(expr().sep0(comma()))
        .skip(mark(Punct::RBracket)))]
    List(Vec<Id<Expr>>),
    #[arm(mark(Punct::LBrace).before(BracesBody).skip(mark(Punct::RBrace)))]
    Braces(BraceItems),
    #[arm(mark(Punct::Underscore).before(items()))]
    Asked(Vec<Noted<Item>>),
}

/// A postfix form.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = SuffixShape)]
pub(crate) enum Suffix {
    #[arm(mark(Punct::Period).before(DotTailShape))]
    Dot(DotTail),
    #[arm(mark(Punct::LBracket)
        .before(Hole::<TypeRule>::new().sep(comma()))
        .skip(mark(Punct::RBracket)))]
    Apply(Many<Id<Expr>>),
    #[arm(mark(Punct::Question))]
    Optional(()),
    #[arm(mark(Punct::Prime))]
    Prime(()),
    #[arm(mark(Punct::LParen)
        .before(expr().sep0(comma()))
        .skip(mark(Punct::RParen)))]
    Call(Vec<Id<Expr>>),
    #[arm(items())]
    Build(Vec<Noted<Item>>),
}

impl Suffix {
    fn from_type(suffix: TypeSuffix) -> Suffix {
        match suffix {
            TypeSuffix::Field(name) => Suffix::Dot(DotTail::Field(name)),
            TypeSuffix::Apply(types) => Suffix::Apply(types),
            TypeSuffix::Optional(()) => Suffix::Optional(()),
        }
    }

    fn into_type(self) -> Option<TypeSuffix> {
        match self {
            Suffix::Dot(DotTail::Field(name)) => Some(TypeSuffix::Field(name)),
            Suffix::Apply(types) => Some(TypeSuffix::Apply(types)),
            Suffix::Optional(()) => Some(TypeSuffix::Optional(())),
            Suffix::Dot(DotTail::Index(_))
            | Suffix::Prime(())
            | Suffix::Call(_)
            | Suffix::Build(_) => None,
        }
    }
}

/// `POST`: an operand and its postfix forms. A node of a looser rule is
/// written between parentheses.
impl Build<Store, Link<Id<Expr>, Prim, Suffix>> for Id<Expr> {
    fn build(link: Link<Id<Expr>, Prim, Suffix>, at: Origin, store: &mut Store) -> Id<Expr> {
        link.visit(&mut PostTier).node(at, store)
    }

    fn pieces(&self, store: &Store) -> Link<Id<Expr>, Prim, Suffix> {
        let tier = tier(*self, store);
        if let Tier::Prim(prim) = tier {
            Link::first(prim)
        } else if let Tier::Post(of, suffix) = tier {
            Link::more(of, suffix)
        } else {
            Link::first(Prim::Type(TypePrim::Paren(ParenItems::Group(*self))))
        }
    }
}

/// The tier of `POST` a link builds: an operand, or a postfix form.
struct PostTier;

impl LinkReading for PostTier {
    type Out = Tier;
}

impl OnLink<First<Prim>> for PostTier {
    fn on_link(&mut self, First(prim): First<Prim>) -> Tier {
        Tier::Prim(prim)
    }
}

impl OnLink<More<Id<Expr>, Suffix>> for PostTier {
    fn on_link(&mut self, More(of, suffix): More<Id<Expr>, Suffix>) -> Tier {
        Tier::Post(of, suffix)
    }
}

/// `TARM`: the links of `POST` that stand where a type is asked. A node of
/// any other form is written between parentheses, as an expression.
impl Build<Store, Link<Id<Expr>, TypePrim, TypeSuffix>> for Id<Expr> {
    fn build(
        link: Link<Id<Expr>, TypePrim, TypeSuffix>,
        at: Origin,
        store: &mut Store,
    ) -> Id<Expr> {
        Id::<Expr>::build(link.visit(&mut PostLink), at, store)
    }

    fn pieces(&self, store: &Store) -> Link<Id<Expr>, TypePrim, TypeSuffix> {
        let link: Link<Id<Expr>, Prim, Suffix> = self.pieces(store);
        link.visit(&mut TypeLink(*self))
    }
}

/// A link of `TARM` as the link of `POST` it is.
struct PostLink;

impl LinkReading for PostLink {
    type Out = Link<Id<Expr>, Prim, Suffix>;
}

impl OnLink<First<TypePrim>> for PostLink {
    fn on_link(&mut self, First(prim): First<TypePrim>) -> Self::Out {
        Link::first(Prim::Type(prim))
    }
}

impl OnLink<More<Id<Expr>, TypeSuffix>> for PostLink {
    fn on_link(&mut self, More(of, suffix): More<Id<Expr>, TypeSuffix>) -> Self::Out {
        Link::more(of, Suffix::from_type(suffix))
    }
}

/// A link of `POST` as `TARM` writes it, where its head or its postfix
/// form is a type's. Any other is the node `0` between parentheses.
struct TypeLink(Id<Expr>);

impl LinkReading for TypeLink {
    type Out = Link<Id<Expr>, TypePrim, TypeSuffix>;
}

impl OnLink<First<Prim>> for TypeLink {
    fn on_link(&mut self, First(prim): First<Prim>) -> Self::Out {
        if let Prim::Type(prim) = prim {
            Link::first(prim)
        } else {
            Link::first(TypePrim::Paren(ParenItems::Group(self.0)))
        }
    }
}

impl OnLink<More<Id<Expr>, Suffix>> for TypeLink {
    fn on_link(&mut self, More(of, suffix): More<Id<Expr>, Suffix>) -> Self::Out {
        if let Some(suffix) = suffix.into_type() {
            Link::more(of, suffix)
        } else {
            Link::first(TypePrim::Paren(ParenItems::Group(self.0)))
        }
    }
}

/// The node a link of a row of type arms builds: the arm alone, or the
/// node before it `op` the arm.
struct Arms<'s> {
    op: InfixOp,
    at: Origin,
    store: &'s mut Store,
}

impl LinkReading for Arms<'_> {
    type Out = Id<Expr>;
}

impl OnLink<First<Id<Expr>>> for Arms<'_> {
    fn on_link(&mut self, First(arm): First<Id<Expr>>) -> Id<Expr> {
        arm
    }
}

impl OnLink<More<Id<Expr>, Id<Expr>>> for Arms<'_> {
    fn on_link(&mut self, More(left, right): More<Id<Expr>, Id<Expr>>) -> Id<Expr> {
        Id::infix(left, self.op, right, self.at, self.store)
    }
}

impl OnLink<More<Id<Expr>, Met>> for Arms<'_> {
    fn on_link(&mut self, More(left, Met(right)): More<Id<Expr>, Met>) -> Id<Expr> {
        Id::infix(left, self.op, right, self.at, self.store)
    }
}

/// `TYPE`: a head, or a union of types and the arm after it. It is the
/// node `ADD` reads the same text into.
impl Build<Store, Link<Id<Expr>, Id<Expr>, Id<Expr>>> for Id<Expr> {
    fn build(link: Link<Id<Expr>, Id<Expr>, Id<Expr>>, at: Origin, store: &mut Store) -> Id<Expr> {
        link.visit(&mut Arms {
            op: InfixOp::UNION,
            at,
            store,
        })
    }

    fn pieces(&self, store: &Store) -> Link<Id<Expr>, Id<Expr>, Id<Expr>> {
        if let Tier::Infix(left, op, right) = tier(*self, store)
            && op == InfixOp::UNION
        {
            Link::more(left, right)
        } else {
            Link::first(*self)
        }
    }
}

/// An arm after a `∩` of a meet of interfaces.
#[derive(Clone, Copy, Walk)]
pub(crate) struct Met(Id<Expr>);

impl Build<Store, Id<Expr>> for Met {
    fn build(arm: Id<Expr>, _: Origin, _: &mut Store) -> Met {
        Met(arm)
    }

    fn pieces(&self, _: &Store) -> Id<Expr> {
        self.0
    }
}

/// `TMEET`: an arm, or a meet of interfaces and the arm after it. It is
/// the node `MUL` reads the same text into.
impl Build<Store, Link<Id<Expr>, Id<Expr>, Met>> for Id<Expr> {
    fn build(link: Link<Id<Expr>, Id<Expr>, Met>, at: Origin, store: &mut Store) -> Id<Expr> {
        link.visit(&mut Arms {
            op: InfixOp::INTER,
            at,
            store,
        })
    }

    fn pieces(&self, store: &Store) -> Link<Id<Expr>, Id<Expr>, Met> {
        if let Tier::Infix(left, op, right) = tier(*self, store)
            && op == InfixOp::INTER
        {
            Link::more(left, Met(right))
        } else {
            Link::first(*self)
        }
    }
}

impl Applies<Store> for Id<Expr> {
    fn infix(left: Id<Expr>, op: InfixOp, right: Id<Expr>, at: Origin, store: &mut Store) -> Self {
        Tier::Infix(left, op, right).node(at, store)
    }

    fn prefix(op: PrefixOp, of: Id<Expr>, at: Origin, store: &mut Store) -> Id<Expr> {
        Tier::Prefix(op, of).node(at, store)
    }

    fn applied(self, store: &Store) -> Applied<Id<Expr>> {
        let tier = tier(self, store);
        if let Tier::Infix(left, op, right) = tier {
            Applied::Infix(left, op, right)
        } else if let Tier::Prefix(op, of) = tier {
            Applied::Prefix(op, of)
        } else {
            Applied::Operand
        }
    }
}

/// What follows the left side of a comparison.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = CmpTailShape)]
pub(crate) enum CmpTail {
    #[arm(OneOf::among(InfixOp::at(Level::CMP)).then(range()))]
    Op((InfixOp, Id<Expr>)),
    #[arm(word(Kw::Is).before(Hole::<PatRule>::new()))]
    Is(Id<Pat>),
}

/// `CMP`: one comparison or one `is` at most, so neither chains.
impl Build<Store, (Id<Expr>, Option<CmpTail>)> for Id<Expr> {
    fn build((left, tail): (Id<Expr>, Option<CmpTail>), at: Origin, store: &mut Store) -> Id<Expr> {
        match tail {
            None => return left,
            Some(CmpTail::Op((op, right))) => Tier::Infix(left, op, right),
            Some(CmpTail::Is(pat)) => Tier::Is(left, pat),
        }
        .node(at, store)
    }

    fn pieces(&self, store: &Store) -> (Id<Expr>, Option<CmpTail>) {
        let tier = tier(*self, store);
        if let Tier::Infix(left, op, right) = tier
            && op.level().is_cmp()
        {
            (left, Some(CmpTail::Op((op, right))))
        } else if let Tier::Is(subject, pat) = tier {
            (subject, Some(CmpTail::Is(pat)))
        } else {
            (*self, None)
        }
    }
}

/// The forms that run to the end of the expression they stand in.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = LooseFormShape)]
pub(crate) enum LooseForm {
    #[arm(Hole::<MatchRule>::new())]
    Match(MatchExpr),
    #[arm(Hole::<BinderRule>::new())]
    Binder(BinderForm),
    #[arm(mark(Punct::Within)
        .before(range())
        .then(mark(Punct::Dot).before(expr()).turn())
        .row())]
    Within((Id<Expr>, Id<Expr>)),
}

/// What `EXPR` reads: a form that runs to the end, or the looser levels
/// of the operator table.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = LooseShape)]
pub(crate) enum Loose {
    #[arm(LooseFormShape)]
    Form(LooseForm),
    #[arm(Hole::<ImplRule>::new())]
    Other(Id<Expr>),
}

impl Build<Store, Loose> for Id<Expr> {
    fn build(form: Loose, at: Origin, store: &mut Store) -> Id<Expr> {
        match form {
            Loose::Form(form) => Tier::Loose(form).node(at, store),
            Loose::Other(node) => node,
        }
    }

    fn pieces(&self, store: &Store) -> Loose {
        if let Tier::Loose(form) = tier(*self, store) {
            Loose::Form(form)
        } else {
            Loose::Other(*self)
        }
    }
}

pub(crate) fn mark(sym: Punct) -> Lit {
    Lit::sym(sym)
}

pub(crate) fn word(word: Kw) -> Lit {
    Lit::kw(word)
}

pub(crate) fn comma() -> Lit {
    mark(Punct::Comma)
}

pub(crate) fn expr() -> Hole<ExprRule> {
    Hole::new()
}

pub(crate) fn range() -> Hole<RangeRule> {
    Hole::new()
}

pub(crate) fn ranged() -> Hole<RangedRule> {
    Hole::new()
}

pub(crate) fn items() -> Hole<ItemsRule> {
    Hole::new()
}

pub(crate) fn key() -> Hole<KeyRule> {
    Hole::new()
}

rule! {
    /// An expression.
    pub(crate) ExprRule in Store = "EXPR": Id<Expr> => LooseShape.is::<Id<Expr>>()
}

rule! {
    /// A choice between values by cases. As an operand it stands between
    /// parentheses, and so does one that is a case's value.
    pub(crate) MatchRule in Store = "MATCH": MatchExpr => word(Kw::Match)
        .before(Hole::<ImplRule>::new())
        .then(Hole::<CaseRule>::new().turn().some())
        .is::<MatchExpr>()
        .row()
}

rule! {
    /// A quantifier. It runs to the end of the expression, so as an
    /// operand it stands between parentheses. Only `min` and `max` have an
    /// order to take keys. It is a row: its filter, its body and each of
    /// its keys start a part.
    pub(crate) BinderRule in Store = "BINDER": BinderForm => BinderShape.row()
}

rule! {
    /// `⇒` and `⇔`, which group to the right.
    pub(crate) ImplRule in Store = "IMPL": Id<Expr> => Hole::<JunctRule>::new().infix(Level::IMPL)
}

rule! {
    /// A row of `∧` or a row of `∨`. The two do not mix: parentheses say
    /// which is read first.
    pub(crate) JunctRule in Store = "JUNCT": Id<Expr> =>
        Hole::<NotRule>::new().unmixed(Level::AND, Level::OR)
}

rule! {
    /// A prefix operator of logic or time before its one tight operand, or
    /// a comparison.
    pub(crate) NotRule in Store = "NOT": Id<Expr> =>
        Hole::<CmpRule>::new().prefix::<TightRule>(Level::NOT)
}

rule! {
    /// What a prefix operator of logic or time takes: another such
    /// operator with its operand, or a postfix form, which a group is.
    pub(crate) TightRule in Store = "TIGHT": Id<Expr> =>
        Hole::<PostRule>::new().prefix::<TightRule>(Level::NOT)
}

rule! {
    /// One comparison, or one `is` with its pattern. It is a row of its
    /// two sides.
    pub(crate) CmpRule in Store = "CMP": Id<Expr> =>
        range().then(CmpTailShape.turn().single()).is::<Id<Expr>>().row()
}

rule! {
    /// The items between the braces of a constructed value.
    pub(crate) ItemsRule in Store = "ITEMS": Vec<Noted<Item>> =>
        Hole::<ItemRule>::new().noted().sep0(comma()).braced()
}

rule! {
    /// `a .. b`. A value that is no comparison stands at this rule: a
    /// binder's set, a hole's set and its interim.
    pub(crate) RangeRule in Store = "RANGE": Id<Expr> => Hole::<AddRule>::new().infix(Level::RANGE)
}

rule! {
    /// Sums.
    pub(crate) AddRule in Store = "ADD": Id<Expr> => Hole::<MulRule>::new().infix(Level::ADD)
}

rule! {
    /// Products.
    pub(crate) MulRule in Store = "MUL": Id<Expr> => Hole::<NegRule>::new().infix(Level::MUL)
}

rule! {
    /// The prefix `-`.
    pub(crate) NegRule in Store = "NEG": Id<Expr> => Hole::<PostRule>::new().prefix::<NegRule>(Level::NEG)
}

rule! {
    /// An operand and the postfix forms that apply to it.
    pub(crate) PostRule in Store = "POST": Id<Expr> => Hole::<PrimRule>::new().chain(SuffixShape)
}

rule! {
    /// An operand: a name, a literal or a group.
    pub(crate) PrimRule in Store = "PRIM": Prim => PrimShape
}

rule! {
    /// One item of a constructed value.
    pub(crate) ItemRule in Store = "ITEM": Item => ItemShape.is::<Item>()
}

rule! {
    /// A type: the expressions that stand where a declaration asks one.
    /// Any other expression stands there between parentheses. A union is
    /// a row of its arms.
    pub(crate) TypeRule in Store = "TYPE": Id<Expr> => Hole::<TypeMeetRule>::new()
        .chain(mark(Punct::Union).before(Hole::<TypeMeetRule>::new()).turn())
        .row()
}

rule! {
    /// A meet of interfaces, or one arm.
    pub(crate) TypeMeetRule in Store = "TMEET": Id<Expr> => Hole::<TypeArmRule>::new()
        .chain(mark(Punct::Inter).before(Hole::<TypeArmRule>::new().is::<Met>()))
}

rule! {
    /// One arm of a type.
    pub(crate) TypeArmRule in Store = "TARM": Id<Expr> => TypePrimShape.chain(TypeSuffixShape)
}

rule! {
    /// Non-empty suffixes, meets, and unions after the leading operand of a type.
    pub(crate) TypeTailRule in Store = "TTAIL": TypeTailSome => TypeTailShape
}

rule! {
    /// A type that ends its form, where a `where` refines it with no
    /// parentheses around the two.
    pub(crate) TypeWhereRule in Store = "TYPEW": Id<Expr> => Hole::<TypeRule>::new()
        .then(word(Kw::Where).before(expr()).opt())
        .is::<RefineWhere>()
        .is::<Id<Expr>>()
}

rule! {
    /// A value the design has not decided.
    pub(crate) HoleRule in Store = "HOLE": ValueHole => mark(Punct::Question)
        .before(HoleBoundShape.opt())
        .then(word(Kw::Interim).before(range()).opt())
        .is::<ValueHole>()
}

rule! {
    /// What a declaration gives where it takes a value.
    pub(crate) ValueRule in Store = "VALUE": ValueExpr => ValueShape
}
