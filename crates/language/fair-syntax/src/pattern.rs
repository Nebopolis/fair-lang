//! The patterns of the language and the case that holds them, as tree
//! types and the grammar that reads and writes them. A pattern says by its
//! spelling what each part of it is: `@x` binds, a bare name is a value,
//! and `∈` asks a type.

use fair_base::{Is, Name};
use fair_lang_base::{Diagnosed, Id};

use crate::climb::Tokens;
use crate::expression::{Expr, ImplRule, TypeRule, comma, mark, word};
use crate::member::{Member, Path, member, path};
use crate::shape::{Compose, Hole, Ident, NumberLex, ShapeRead, Terminal, Write};
use crate::store::Store;
use crate::text::PlainTextLex;
use crate::token::{Num, Punct};
use crate::tree::Many;
use crate::{Build, Choice, Kw, Walk, rule, tokens};

tokens! {
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Is)]
    #[is(on = Truth)]
    pub(crate) enum Truths {
        /// `true`.
        #[is(built = "pub(crate)")]
        True = Kw(True),
        /// `false`.
        #[is(built = "pub(crate)")]
        False = Kw(False),
    } on Truth
}

/// `true` or `false`.
#[derive(Clone, Copy, Hash, Debug, Diagnosed)]
pub(crate) struct Truth(pub(crate) Truths);

impl Truth {
    /// The truth it writes.
    #[must_use]
    pub(crate) fn value(self) -> bool {
        match self.0 {
            Truths::True => true,
            Truths::False => false,
        }
    }

    /// The truth that writes `value`.
    pub(crate) const fn of(value: bool) -> Truth {
        if value { Truth::TRUE } else { Truth::FALSE }
    }
}

tokens! {
    /// `etc`: there is more than is stated.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub(crate) enum Etc {
        /// `etc`.
        Etc = Kw(Etc),
    }
}

tokens! {
    /// The `-` before a number in a pattern.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub(crate) enum PatSign {
        /// `-`.
        Minus = Punct(Minus),
    }
}

/// A number in a pattern, with its sign.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Signed {
    /// The `-` before it, where it has one.
    pub(crate) sign: Option<PatSign>,
    /// The number.
    pub(crate) number: Num,
}

/// A number, or every number from one to another: `3`, `0 .. 8`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct NumPat {
    /// The number, or the least of them.
    pub(crate) low: Signed,
    /// The greatest of them, where the pattern is a range.
    pub(crate) high: Option<Signed>,
}

/// A field and the pattern its value is matched with: `state = queued`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct FieldIs {
    /// The field.
    pub(crate) name: Id<Member>,
    /// What its value is matched with.
    pub(crate) pat: Id<Pat>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = FieldPatShape, on = FieldPat)]
pub(crate) enum FieldPatIs {
    /// `f = p`: the field's value is matched with a pattern.
    #[arm(member().skip(mark(Punct::Eq)).then(pattern()).is::<FieldIs>())]
    Is(FieldIs),
    /// `@f`: the field's value is bound to a local of the field's name.
    #[arm(bind())]
    Bind(Id<Name>),
}

/// One field of a variant or a record in a pattern.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct FieldPat(pub(crate) FieldPatIs);

/// The fields a pattern asks of a variant or a record.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct FieldPats {
    /// The fields matched or bound.
    pub(crate) fields: Vec<FieldPat>,
    /// `etc`, which leaves the other fields unmatched.
    pub(crate) etc: Option<Etc>,
}

/// A value by its name, with the fields asked of it: `queued`,
/// `jobs.retry { until = @t, etc }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct NamedPat {
    /// The name, with the members read of it.
    pub(crate) path: Path,
    /// The fields between braces. A name with no braces is a value: a
    /// variant, a subset or a const.
    pub(crate) fields: Option<FieldPats>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = RestShape, on = Rest)]
pub(crate) enum RestIs {
    /// `...@rest` binds them as a list.
    #[arm(mark(Punct::Spread).before(bind()))]
    Bind(Id<Name>),
    /// `etc` leaves them unmatched, as it does the fields of a record.
    #[arm(Etc::any())]
    Etc(Etc),
}

/// What a list pattern does with the items after those it matches.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct Rest(pub(crate) RestIs);

/// A list by its items: `[]`, `[a, b]`, `[@line, ...@rest]`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct ListPat {
    /// The patterns of the first items, in order.
    pub(crate) items: Vec<Id<Pat>>,
    /// What is done with the items after them. With none, the list has
    /// no more items.
    pub(crate) rest: Option<Rest>,
}

/// A tuple by its items: `(a, b)` or `(a, b, c)`. Always has at least two elements.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) struct TuplePat {
    /// The patterns of the elements, in order (always at least two).
    pub(crate) items: Vec<Id<Pat>>,
}

/// Comma-separated tuple pattern elements `(p, q, ...)` with at least two elements.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TuplePatBody;

impl crate::Shape for TuplePatBody {
    type Out = TuplePat;

    fn start<R: crate::Starts>(&self, rules: &mut R) -> crate::Start {
        pattern()
            .then(comma().before(pattern()).some())
            .start(rules)
    }

    fn gram(&self, rules: &mut crate::Rules) -> crate::Gram {
        pattern().then(comma().before(pattern()).some()).gram(rules)
    }
}

impl ShapeRead<Store> for TuplePatBody {
    fn read(
        &self,
        cur: &mut crate::Cursor<'_, Store>,
    ) -> Result<TuplePat, fair_lang_base::Reported> {
        let pat = pattern();
        let sep = comma();
        let first = pat.read(cur)?;
        sep.read(cur)?;
        let mut items = vec![first, pat.read(cur)?];
        while cur.starts(&sep) {
            sep.read(cur)?;
            items.push(pat.read(cur)?);
        }
        Ok(TuplePat { items })
    }
}

impl Write<Store> for TuplePatBody {
    fn write(&self, value: &TuplePat, out: &mut crate::Printer<'_, Store>) {
        out.list(|out| comma().between(&pattern(), &value.items, out));
    }
}

/// `@x` or `@x ∈ T`: binds the matched value, optionally testing its type.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct BindPat {
    /// The name bound.
    pub(crate) name: Id<Name>,
    /// The type tested, where `@x ∈ T` is written.
    pub(crate) in_ty: Option<Id<Expr>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = PatShape, on = Pat)]
pub(crate) enum PatIs {
    /// `_` matches any value.
    #[arm(mark(Punct::Underscore))]
    Wild,
    /// `@x` or `@x ∈ T` matches and binds a value, optionally testing its type.
    #[arm(bind()
        .then(mark(Punct::In).before(Hole::<TypeRule>::new()).opt())
        .is::<BindPat>())]
    Bind(BindPat),
    /// `∈ T` matches a value of the type.
    #[arm(mark(Punct::In).before(Hole::<TypeRule>::new()))]
    In(Id<Expr>),
    /// A value by its name, with the fields asked of it.
    #[arm(path()
        .then(
Hole::<FieldPatRule>::new()
        .sep_end(comma(), Etc::any())
        .is::<FieldPats>()
        .braced()
        .opt(),
)
        .is::<NamedPat>())]
    Named(NamedPat),
    /// A number or a range of numbers.
    #[arm(signed().then(mark(Punct::Range).before(signed()).opt()).is::<NumPat>())]
    Number(NumPat),
    /// A text.
    #[arm(Terminal(PlainTextLex))]
    Text(Box<str>),
    /// `true` or `false`.
    #[arm(Truth::any())]
    Truth(Truth),
    /// `none`.
    #[arm(word(Kw::None))]
    None,
    /// `{p, q}` matches a value that any one of the patterns matches.
    #[arm(pattern().sep(comma()).braced())]
    Set(Many<Id<Pat>>),
    /// A list by its items.
    #[arm(pattern().sep_end(comma(), RestShape).is::<ListPat>().bracketed())]
    List(ListPat),
    /// A tuple by its elements: `(p, q, ...)`.
    #[arm(TuplePatBody.parened())]
    Tuple(TuplePat),
}

/// A pattern. Another crate reads it through its handle's fold,
/// [`PatFold`](crate::PatFold).
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct Pat(pub(crate) PatIs);

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = PatsShape, on = Pats)]
pub(crate) enum PatsIs {
    /// One pattern for each value matched.
    #[arm(pattern().sep(comma()))]
    Each(Many<Id<Pat>>),
    /// `else`: every value no case before this one took.
    #[arm(word(Kw::Else))]
    Else,
}

/// What a case matches.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) struct Pats(pub(crate) PatsIs);

impl Pats {
    /// One pattern for each value matched, none for `else`.
    pub(crate) const fn many(&self) -> Option<&Many<Id<Pat>>> {
        match &self.0 {
            PatsIs::Each(each) => Some(each),
            PatsIs::Else => None,
        }
    }
}

/// One case: `| PATS when GUARD → VALUE`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Case {
    /// What the case matches.
    pub(crate) pats: Pats,
    /// The condition over what the patterns bound.
    pub(crate) when: Option<Id<Expr>>,
    /// The value the case gives.
    pub(crate) then: Id<Expr>,
}

fn pattern() -> Hole<PatRule> {
    Hole::new()
}

pub(crate) fn bind() -> Hole<BindRule> {
    Hole::new()
}

rule! {
    /// `@x`: the name a pattern binds what it matches to.
    pub(crate) BindRule in Store = "BIND": Id<Name> => mark(Punct::At).before(Ident)
}

fn signed() -> impl ShapeRead<Store, Out = Signed> + Write<Store> {
    PatSign::any()
        .opt()
        .then(Terminal(NumberLex))
        .is::<Signed>()
}

rule! {
    /// A pattern, kept as a node.
    pub(crate) PatRule in Store = "PATTERN": Id<Pat> => PatShape.kept()
}

rule! {
    /// One field of a pattern.
    pub(crate) FieldPatRule in Store = "FPAT": FieldPat => FieldPatShape
}

rule! {
    /// What a case matches.
    pub(crate) PatsRule in Store = "PATS": Pats => PatsShape
}

rule! {
    /// One case of a `match` or of a function.
    pub(crate) CaseRule in Store = "CASE": Case => mark(Punct::Bar)
        .before(Hole::<PatsRule>::new())
        .then(word(Kw::When).before(Hole::<ImplRule>::new()).opt())
        .skip(mark(Punct::Arrow))
        .then(Hole::<ImplRule>::new())
        .is::<Case>()
}
