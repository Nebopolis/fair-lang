//! Shapes: the pieces a grammar is composed of. One shape value reads its
//! tokens into a value, writes the value back as the tokens, and describes
//! itself for the conflict walk and the grammar text, so a form has one
//! description. A shape decides by the next token alone.

use std::marker::PhantomData;

use fair_base::{Decimal, Name};
use fair_lang_base::{Id, Reported};

use crate::cursor::Cursor;
use crate::lex::Comment;
use crate::ops::Level;
use crate::print::Printer;
use crate::rules::{Gram, Part, Rules, Start, Starts};
use crate::token::{FixedSpelling, Num, NumLit, OpenClass, Punct, Quantity, Tok, TokClass};
use crate::tree::{
    ForkOver, Forked, Forks, Grows, Line, ListOver, Listing, Many, Noted, Origin, Over,
};
use crate::{Kw, Spelled};

/// A piece of grammar: what it reads as, how it starts, and its
/// description.
pub(crate) trait Shape {
    /// What the piece reads as.
    type Out;

    /// The tokens the piece may start with and whether it may read none.
    /// A rule's start is asked of `rules`, which knows each rule's once.
    fn start<R: Starts>(&self, rules: &mut R) -> Start;

    /// What the piece reads, as a grammar writes it. A part's description
    /// is [`Part::of`] the part.
    fn gram(&self, rules: &mut Rules) -> Gram;
}

/// A shape that reads its tokens into its value. `S` is the store of the
/// nodes it reads into.
pub(crate) trait ShapeRead<S>: Shape {
    /// Reads the piece from the tokens at the cursor.
    ///
    /// # Errors
    /// A token does not fit. The cursor stays at it.
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported>;
}

/// A shape that writes its value back as its tokens.
pub(crate) trait Write<S>: Shape {
    /// Writes `value` as the tokens the piece reads it from.
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>);
}

/// The two directions between a tree type and the pieces its shape reads,
/// in one impl. It is the one way a node of a tree is made: a reader calls
/// `build` with the bytes the pieces were read from, and a tool that
/// builds a tree without text calls it with [`Origin::Made`]. The derive
/// `Build` writes both directions of a struct from its fields.
pub(crate) trait Build<S, Pieces>: Sized {
    /// The value `pieces` make. A node that is kept in `store` is put
    /// there, with `at` as where it came from, and the value is its id.
    fn build(pieces: Pieces, at: Origin, store: &mut S) -> Self;

    /// The pieces the value is written from.
    fn pieces(&self, store: &S) -> Pieces;
}

/// Any number of a thing that is written, with what stands around them,
/// only where there is one: `via r { f = v }` and `via r`.
impl<S, T: Clone> Build<S, Option<Vec<T>>> for Vec<T> {
    fn build(some: Option<Vec<T>>, _: Origin, _: &mut S) -> Vec<T> {
        todo!()
    }

    fn pieces(&self, _: &S) -> Option<Vec<T>> {
        todo!()
    }
}

#[derive(Clone, Debug)]
enum Linking<N, Head, Tail> {
    /// A head alone.
    First(First<Head>),
    /// A node and the tail after it.
    More(More<N, Tail>),
}

/// What a node read by a [`Chain`] is made from: a head, or a node of the
/// same type with a tail after it.
#[derive(Clone, Debug)]
pub(crate) struct Link<N, Head, Tail>(Linking<N, Head, Tail>);

/// The head a chain starts with.
#[derive(Clone, Debug)]
pub(crate) struct First<H>(pub(crate) H);

/// A node of a chain and the tail that follows it.
#[derive(Clone, Debug)]
pub(crate) struct More<N, T>(pub(crate) N, pub(crate) T);

/// What a walk of a chain's links answers.
pub(crate) trait LinkReading: fair_base::__derived::Walk {
    /// The answer.
    type Out;
}

/// What a walk says of a link of the form `F`, [`First`] or [`More`],
/// which it takes.
pub(crate) trait OnLink<F>: LinkReading {
    /// The answer for `form`.
    fn on_link(&mut self, form: F) -> Self::Out;
}

/// A walk of both links of a chain.
pub(crate) trait LinkWalk<N, H, T>: OnLink<First<H>> + OnLink<More<N, T>> {}

impl<N, H, T, W: ?Sized + OnLink<First<H>> + OnLink<More<N, T>>> LinkWalk<N, H, T> for W {}

impl<N, H, T> Link<N, H, T> {
    /// The link of a chain's head.
    pub(crate) const fn first(head: H) -> Link<N, H, T> {
        todo!()
    }

    /// The link of the node `node` and the tail after it.
    pub(crate) const fn more(node: N, tail: T) -> Link<N, H, T> {
        todo!()
    }

    /// What `with` reads the link as. It takes the link, so its parts
    /// move into what `with` builds.
    pub(crate) fn visit<W: LinkWalk<N, H, T> + ?Sized>(self, with: &mut W) -> W::Out {
        todo!()
    }
}

/// A named rule of the grammar, which a [`Hole`] reads by its type. A rule
/// may reach itself through a hole, but not as its own first part: the
/// conflict walk reports such a rule.
pub(crate) trait Entry: 'static {
    /// The store its shape reads into.
    type Store;
    /// What the rule reads as.
    type Out;
    /// The rule's name in the grammar text.
    const NAME: &'static str;
    /// The shape of the rule.
    fn shape() -> impl ShapeRead<Self::Store, Out = Self::Out> + Write<Self::Store>;
}

/// The ways one shape is composed into another.
pub(crate) trait Compose: Shape + Sized {
    /// This and then `next`, as the two values.
    fn then<B: Shape>(self, next: B) -> Seq<Self, B> {
        todo!()
    }

    /// This, which reads as nothing, and then `next`, as `next`'s value.
    fn before<B: Shape>(self, next: B) -> Pre<Self, B>
    where
        Self: Shape<Out = ()>,
    {
        todo!()
    }

    /// This and then `next`, which reads as nothing, as this one's value.
    fn skip<B: Shape<Out = ()>>(self, next: B) -> Suf<Self, B> {
        todo!()
    }

    /// This or nothing.
    fn opt(self) -> Opt<Self> {
        todo!()
    }

    /// This any number of times.
    fn rep(self) -> Rep<Self> {
        todo!()
    }

    /// One or more of this with `mark` between each two.
    fn sep(self, mark: Lit) -> Sep<Self> {
        todo!()
    }

    /// Any number of this, none too, with `mark` between each two.
    fn sep0(self, mark: Lit) -> Sep0<Self> {
        todo!()
    }

    /// Any number of this with `mark` between each two, where `end` may
    /// stand after the last one or alone: `a, b, etc`, `etc`, or nothing.
    fn sep_end<E: Shape>(self, mark: Lit, end: E) -> SepEnd<Self, E> {
        todo!()
    }

    /// This, as the tree type `T` its parts build.
    fn is<T>(self) -> As<Self, T> {
        todo!()
    }

    /// This, kept as a node with where it came from and read as the
    /// node's id.
    fn kept(self) -> Kept<Self> {
        todo!()
    }

    /// This, with where it was read from, for a tree type that keeps
    /// the value as a node of an arena its other parts choose.
    fn placed(self) -> Placed<Self> {
        todo!()
    }

    /// This and then any number of `tail`, built into one node `N` a link
    /// at a time.
    fn chain<N, T: Shape>(self, tail: T) -> Chain<Self, T, N> {
        todo!()
    }

    /// This as a whole line with any number of lines of `under` under it.
    fn over<C: Shape>(self, under: C) -> Block<Self, C> {
        todo!()
    }

    /// This and then `tail` as a whole line, or this as a whole line with
    /// one or more lines of `case` under it in the tail's place, and then
    /// any number of lines of `rest` under it.
    fn fork<A: Shape, C: Shape, R: Shape>(self, tail: A, case: C, rest: R) -> Fork<Self, A, C, R> {
        todo!()
    }

    /// This and then one or more of `item` with `mark` between each two,
    /// as a whole line, or this as a whole line with each item on a line
    /// under it after `mark`, and then any number of lines of `rest`
    /// under it. The two layouts say the same.
    fn listed<I: Shape, R: Shape>(self, item: I, mark: Lit, rest: R) -> Listed<Self, I, R> {
        todo!()
    }

    /// This as an item of a list between brackets, with the comments on
    /// lines of their own before it and the comment that ends its line.
    fn noted(self) -> Notes<Self> {
        todo!()
    }

    /// This as a row the printer may write a part to a line: what stands
    /// before the first [`Compose::turn`] in it, and then each turn.
    fn row(self) -> Rowed<Self> {
        todo!()
    }

    /// This as the start of a part of the row it stands in.
    fn turn(self) -> Turn<Self> {
        todo!()
    }

    /// This, or the value `or` where it does not stand.
    fn or(self, or: Self::Out) -> OrElse<Self> {
        todo!()
    }

    /// This or nothing, and no second one after it.
    fn single(self) -> Single<Self> {
        todo!()
    }

    /// One or more of this with no mark between them.
    fn some(self) -> Some1<Self> {
        todo!()
    }

    /// This between `(` and `)`.
    fn parened(self) -> Suf<Pre<Lit, Self>, Lit> {
        todo!()
    }

    /// This between `[` and `]`.
    fn bracketed(self) -> Suf<Pre<Lit, Self>, Lit> {
        todo!()
    }

    /// This between `{` and `}`.
    fn braced(self) -> Suf<Pre<Lit, Self>, Lit> {
        todo!()
    }

    /// This as the operand of the infix operators of `level`, which group
    /// as the level says.
    fn infix(self, level: Level) -> crate::climb::Binary<Self> {
        todo!()
    }

    /// This as the operand of a row of the infix operators of `one` level
    /// or of the `other`, which do not mix.
    fn unmixed(self, one: Level, other: Level) -> crate::climb::Unmixed<Self> {
        todo!()
    }

    /// A prefix operator of `level` and then the rule `E`, or this where
    /// no such operator stands.
    fn prefix<E: Entry>(self, level: Level) -> crate::climb::Prefixed<Self, E> {
        todo!()
    }
}

impl<A: Shape> Compose for A {}

/// One keyword or one mark. It reads as nothing, since its spelling is all
/// it says.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lit(FixedSpelling);

impl From<Kw> for Lit {
    fn from(word: Kw) -> Lit {
        todo!()
    }
}

impl From<Punct> for Lit {
    fn from(sym: Punct) -> Lit {
        todo!()
    }
}

impl Lit {
    /// The keyword `word`.
    #[must_use]
    pub(crate) const fn kw(word: Kw) -> Lit {
        todo!()
    }

    /// The mark `sym`.
    #[must_use]
    pub(crate) const fn sym(sym: Punct) -> Lit {
        todo!()
    }

    /// The class of the one token it reads.
    #[must_use]
    pub(crate) const fn class(self) -> TokClass {
        todo!()
    }

    /// How the token is spelled.
    #[must_use]
    pub(crate) const fn spelling(self) -> &'static str {
        todo!()
    }

    /// Writes `items` with the mark between each two, each after the
    /// first as an item of the list being written.
    pub(crate) fn between<'a, S, A: Write<S>>(
        self,
        shape: &A,
        items: impl IntoIterator<Item = &'a A::Out>,
        out: &mut Printer<'_, S>,
    ) where
        A::Out: 'a,
    {
        todo!()
    }

    /// Writes the mark where it ends an item of the list being written.
    fn ends_item<S>(self, out: &mut Printer<'_, S>) {
        todo!()
    }
}

impl Shape for Lit {
    type Out = ();

    fn start<R: Starts>(&self, _: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, _: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S> ShapeRead<S> for Lit {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<(), Reported> {
        todo!()
    }
}

impl<S> Write<S> for Lit {
    fn write(&self, (): &(), out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A kind of token that a [`Terminal`] reads whole: the class it is, what
/// a token of it holds, and the value a tree keeps of it.
pub(crate) trait Lexeme {
    /// The class a grammar writes it as, and a miss names.
    const CLASS: TokClass;
    /// Every class it reads: its own, and any it takes as well.
    const READS: &'static [TokClass] = &[Self::CLASS];
    /// What a tree holds of it.
    type Node;
    /// What a token of it holds.
    type Token<'t>;

    /// What `tok` holds, where it is a token of this lexeme.
    fn token(tok: &Tok) -> Option<Self::Token<'_>>;
}

/// A lexeme whose value a tree keeps with its nodes in the store `S`.
pub(crate) trait Keeps<S>: Lexeme {
    /// The value of `token`, which came from `at`, with any name it holds
    /// made a node in `store`.
    fn keep(token: Self::Token<'_>, at: Origin, store: &mut S) -> Self::Node;

    /// Writes `node` as its one token.
    fn put(node: &Self::Node, out: &mut Printer<'_, S>);
}

/// One token of the lexeme `L`, read as the value a tree keeps of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Terminal<L>(pub L);

impl<L: Lexeme> Shape for Terminal<L> {
    type Out = L::Node;

    fn start<R: Starts>(&self, _: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, _: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, L: Keeps<S>> ShapeRead<S> for Terminal<L> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<L::Node, Reported> {
        todo!()
    }
}

impl<S, L: Keeps<S>> Write<S> for Terminal<L> {
    fn write(&self, node: &L::Node, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A name as its word alone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NameLex;

impl Lexeme for NameLex {
    const CLASS: TokClass = TokClass::open(OpenClass::NAME);
    type Node = Name;
    type Token<'t> = &'t Name;

    fn token(tok: &Tok) -> Option<&Name> {
        todo!()
    }
}

impl<S> Keeps<S> for NameLex {
    fn keep(name: &Name, _: Origin, _: &mut S) -> Name {
        todo!()
    }

    fn put(name: &Name, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// Any number, with a unit or with none. Its unit is kept as a name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NumberLex;

impl Lexeme for NumberLex {
    const CLASS: TokClass = TokClass::open(OpenClass::NUMBER);
    const READS: &'static [TokClass] = &[
        TokClass::open(OpenClass::NUMBER),
        TokClass::open(OpenClass::QUANTITY),
    ];
    type Node = Num;
    type Token<'t> = &'t NumLit;

    fn token(tok: &Tok) -> Option<&NumLit> {
        todo!()
    }
}

impl<S: Grows<Name>> Keeps<S> for NumberLex {
    fn keep(number: &NumLit, at: Origin, store: &mut S) -> Num {
        todo!()
    }

    fn put(number: &Num, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A number with its unit written against it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct QuantityLex;

impl Lexeme for QuantityLex {
    const CLASS: TokClass = TokClass::open(OpenClass::QUANTITY);
    type Node = Quantity;
    type Token<'t> = (Decimal, &'t Name);

    fn token(tok: &Tok) -> Option<(Decimal, &Name)> {
        todo!()
    }
}

impl<S: Grows<Name>> Keeps<S> for QuantityLex {
    fn keep((value, unit): (Decimal, &Name), at: Origin, store: &mut S) -> Quantity {
        todo!()
    }

    fn put(quantity: &Quantity, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// The one token that spells `value` of the unit `unit` names.
fn spelled<S: Grows<Name>>(value: Decimal, unit: Option<Id<Name>>, out: &Printer<'_, S>) -> NumLit {
    todo!()
}

/// The name a line declares. It reads as [`Ident`] does and says to the
/// cursor that this is the line's name, so a head that fails after it
/// keeps the name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Declares;

impl Shape for Declares {
    type Out = Id<Name>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S: Grows<Name>> ShapeRead<S> for Declares {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Id<Name>, Reported> {
        todo!()
    }
}

impl<S: Grows<Name>> Write<S> for Declares {
    fn write(&self, id: &Id<Name>, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// Any name. Each name written is a node of its own, with where it came
/// from, and is read as that node's id.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ident;

impl Shape for Ident {
    type Out = Id<Name>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S: Grows<Name>> ShapeRead<S> for Ident {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Id<Name>, Reported> {
        todo!()
    }
}

impl<S: Grows<Name>> Write<S> for Ident {
    fn write(&self, id: &Id<Name>, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// One shape and then another, read as the two values.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seq<A, B>(pub A, pub B);

impl<A: Shape, B: Shape> Shape for Seq<A, B> {
    type Out = (A::Out, B::Out);

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>, B: ShapeRead<S>> ShapeRead<S> for Seq<A, B> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>, B: Write<S>> Write<S> for Seq<A, B> {
    fn write(&self, (a, b): &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape that reads as nothing and then another, read as the other's value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pre<A, B>(Seq<A, B>);

impl<A: Shape<Out = ()>, B: Shape> Shape for Pre<A, B> {
    type Out = B::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S, Out = ()>, B: ShapeRead<S>> ShapeRead<S> for Pre<A, B> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<B::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S, Out = ()>, B: Write<S>> Write<S> for Pre<A, B> {
    fn write(&self, value: &B::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape and then one that reads as nothing, read as the first one's value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Suf<A, B>(Seq<A, B>);

impl<A: Shape, B: Shape<Out = ()>> Shape for Suf<A, B> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>, B: ShapeRead<S, Out = ()>> ShapeRead<S> for Suf<A, B> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>, B: Write<S, Out = ()>> Write<S> for Suf<A, B> {
    fn write(&self, value: &A::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape or nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opt<A>(pub A);

impl<A: Shape> Shape for Opt<A> {
    type Out = Option<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Opt<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Opt<A> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape any number of times.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rep<A>(pub A);

impl<A: Shape> Shape for Rep<A> {
    type Out = Vec<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Rep<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Rep<A> {
    fn write(&self, values: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// One or more of a shape with no mark between them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Some1<A>(A);

impl<A: Shape> Shape for Some1<A> {
    type Out = Many<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Some1<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Some1<A> {
    fn write(&self, items: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// One or more of a shape with a mark between each two.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sep<A>(pub A, pub Lit);

impl<A: Shape> Shape for Sep<A> {
    type Out = Many<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Sep<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Sep<A> {
    fn write(&self, items: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// Any number of a shape, none too, with a mark between each two.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sep0<A>(Sep<A>);

impl<A: Shape> Shape for Sep0<A> {
    type Out = Vec<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Sep0<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Sep0<A> {
    fn write(&self, items: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// Any number of a shape with a mark between each two, where an end part
/// may stand after the last one or alone: `a, b, etc`. Every pair of items
/// and an end is one it writes, the pair of none too.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SepEnd<A, E>(pub A, pub Lit, pub E);

impl<A: Shape, E: Shape> Shape for SepEnd<A, E> {
    type Out = (Vec<A::Out>, Option<E::Out>);

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>, E: ShapeRead<S>> ShapeRead<S> for SepEnd<A, E> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>, E: Write<S>> Write<S> for SepEnd<A, E> {
    fn write(&self, (items, end): &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape read as the tree type its parts build.
#[derive(Debug)]
pub(crate) struct As<A, T>(A, PhantomData<fn() -> T>);

impl<A: Shape, T> Shape for As<A, T> {
    type Out = T;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>, T: Build<S, A::Out>> ShapeRead<S> for As<A, T> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<T, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>, T: Build<S, A::Out>> Write<S> for As<A, T> {
    fn write(&self, value: &T, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape whose value is kept as a node, with where it came from, and
/// read as the node's id.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kept<A>(pub A);

impl<A: Shape> Shape for Kept<A> {
    type Out = Id<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S: Grows<A::Out>, A: ShapeRead<S>> ShapeRead<S> for Kept<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S: Grows<A::Out>, A: Write<S>> Write<S> for Kept<A> {
    fn write(&self, id: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape read as its value and where the value came from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed<A>(pub A);

impl<A: Shape> Shape for Placed<A> {
    type Out = (A::Out, Origin);

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Placed<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Placed<A> {
    fn write(&self, (value, _): &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// The rule of the entry `E`, read where the hole stands.
#[derive(Debug)]
pub(crate) struct Hole<E>(PhantomData<fn() -> E>);

impl<E> Hole<E> {
    /// The hole that reads the entry `E`.
    #[must_use]
    pub(crate) const fn new() -> Hole<E> {
        todo!()
    }
}

impl<E> Default for Hole<E> {
    fn default() -> Hole<E> {
        todo!()
    }
}

impl<E: Entry> Shape for Hole<E> {
    type Out = E::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<E: Entry> ShapeRead<E::Store> for Hole<E> {
    fn read(&self, cur: &mut Cursor<'_, E::Store>) -> Result<E::Out, Reported> {
        todo!()
    }
}

impl<E: Entry> Write<E::Store> for Hole<E> {
    fn write(&self, value: &E::Out, out: &mut Printer<'_, E::Store>) {
        todo!()
    }
}

/// A head and then any number of tails, built into one node `N` a link at
/// a time: `f`, then `f(a)`, then `f(a).b`.
#[derive(Debug)]
pub(crate) struct Chain<H, T, N>(Seq<H, Rep<T>>, PhantomData<fn() -> N>);

impl<H: Shape, T: Shape, N> Shape for Chain<H, T, N> {
    type Out = N;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, H: ShapeRead<S>, T: ShapeRead<S>, N: Build<S, Link<N, H::Out, T::Out>>> ShapeRead<S>
    for Chain<H, T, N>
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<N, Reported> {
        todo!()
    }
}

impl<S, H: Write<S>, T: Write<S>, N: Build<S, Link<N, H::Out, T::Out>>> Write<S>
    for Chain<H, T, N>
{
    fn write(&self, node: &N, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A chain unwound from its last link to its head, each tail kept on the
/// way, as many as a line holds. It answers the head, none where the
/// chain is too deep to write.
struct Unwound<'o, 'p, S, N, H, T> {
    out: &'o mut Printer<'p, S>,
    store: &'p S,
    tails: Vec<T>,
    head: PhantomData<fn() -> (N, H)>,
}

impl<S, N, H, T> LinkReading for Unwound<'_, '_, S, N, H, T> {
    type Out = Option<H>;
}

impl<S, N, H, T> OnLink<First<H>> for Unwound<'_, '_, S, N, H, T> {
    fn on_link(&mut self, First(head): First<H>) -> Option<H> {
        todo!()
    }
}

impl<S, N: Build<S, Link<N, H, T>>, H, T> OnLink<More<N, T>> for Unwound<'_, '_, S, N, H, T> {
    fn on_link(&mut self, More(before, last): More<N, T>) -> Option<H> {
        todo!()
    }
}

/// A head that is a whole line, and any number of lines under it. The
/// head reads as its value or as its error, and the lines under it are
/// read either way, so an error in a head costs the lines under it
/// nothing. A block ends its line: the conflict walk reports a token
/// after one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block<H, C>(H, C);

impl<H: Shape, C: Shape> Shape for Block<H, C> {
    type Out = Over<H::Out, C::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, H: ShapeRead<S>, C: ShapeRead<S>> ShapeRead<S> for Block<H, C> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, H: Write<S>, C: Write<S>> Write<S> for Block<H, C> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A head that ends on its line with a tail, or is a whole line with one
/// or more case lines under it in the tail's place, and then the lines
/// under it that follow the cases. The case lines are those under the
/// head, from the first, up to the first that starts as a line of the
/// rest does, so a case line that does not read is one error and is no
/// one else's. Which of the two forms a line is shows by whether it has
/// such lines: a tail on a line that has them is the head's error, and a
/// line with neither fails as its tail does. The conflict walk reports a
/// case that starts as a line of the rest does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fork<H, A, C, R> {
    head: H,
    tail: A,
    case: C,
    rest: R,
}

impl<H: Shape, A: Shape, C: Shape, R: Shape> Shape for Fork<H, A, C, R> {
    type Out = ForkOver<H::Out, A::Out, C::Out, R::Out>;

    fn start<T: Starts>(&self, rules: &mut T) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, H: ShapeRead<S>, A: ShapeRead<S>, C: ShapeRead<S>, R: ShapeRead<S>> ShapeRead<S>
    for Fork<H, A, C, R>
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, H: Write<S>, A: Write<S>, C: Write<S>, R: Write<S>> Write<S> for Fork<H, A, C, R> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A head and a row of items, read as a [`Fork`] reads them: the items on
/// the head's line with a mark between each two, or each on a line under
/// it after the mark, and never both. The two say the same and read as
/// the one list, so which one is written is the printer's: the one line
/// where it fits its width and no item's line holds a comment, the lines
/// under the head where not.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Listed<H, I, R> {
    head: H,
    item: I,
    mark: Lit,
    rest: R,
}

/// The fork a [`Listed`] reads as.
type ListedFork<'a, H, I, R> = Fork<&'a H, Sep<Placed<&'a I>>, Pre<Lit, &'a I>, &'a R>;

impl<H: Shape, I: Shape, R: Shape> Listed<H, I, R> {
    const fn fork(&self) -> ListedFork<'_, H, I, R> {
        todo!()
    }
}

impl<H: Shape, I: Shape, R: Shape> Shape for Listed<H, I, R> {
    type Out = ListOver<H::Out, I::Out, R::Out>;

    fn start<T: Starts>(&self, rules: &mut T) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, H: ShapeRead<S>, I: ShapeRead<S>, R: ShapeRead<S>> ShapeRead<S> for Listed<H, I, R> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, H: Write<S>, I: Write<S>, R: Write<S>> Write<S> for Listed<H, I, R> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A comment on a line of its own inside a bracket.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AboveLex;

impl Lexeme for AboveLex {
    const CLASS: TokClass = TokClass::open(OpenClass::ABOVE);
    type Node = Comment;
    type Token<'t> = &'t Comment;

    fn token(tok: &Tok) -> Option<&Comment> {
        todo!()
    }
}

impl<S> Keeps<S> for AboveLex {
    fn keep(comment: &Comment, _: Origin, _: &mut S) -> Comment {
        todo!()
    }

    fn put(comment: &Comment, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A comment that ends a line inside a bracket.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BesideLex;

impl Lexeme for BesideLex {
    const CLASS: TokClass = TokClass::open(OpenClass::BESIDE);
    type Node = Comment;
    type Token<'t> = &'t Comment;

    fn token(tok: &Tok) -> Option<&Comment> {
        todo!()
    }
}

impl<S> Keeps<S> for BesideLex {
    fn keep(comment: &Comment, _: Origin, _: &mut S) -> Comment {
        todo!()
    }

    fn put(comment: &Comment, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// An item of a list between brackets with the comments it holds: any
/// number on lines of their own before it, and one that ends its line.
/// The printer writes a bracket that holds a comment an item to a line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Notes<A>(A);

/// The comments before an item and the item, then the comment after it.
type NotesOf<'a, A> = Seq<Seq<Rep<Terminal<AboveLex>>, &'a A>, Opt<Terminal<BesideLex>>>;

impl<A: Shape> Notes<A> {
    const fn composed(&self) -> NotesOf<'_, A> {
        todo!()
    }
}

impl<A: Shape> Shape for Notes<A> {
    type Out = Noted<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Notes<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Notes<A> {
    fn write(&self, item: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape whose tokens are a row: a first part and then parts that each
/// start at a [`Turn`]. Where a line is too long the printer writes each
/// part of a row on a line of its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rowed<A>(A);

/// A shape that starts a part of the row it stands in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Turn<A>(A);

macro_rules! layout {
    ($( $shape:ident: |$inner:ident, $value:ident, $out:ident| $write:expr; )*) => {$(
        impl<A: Shape> Shape for $shape<A> {
            type Out = A::Out;

            fn start<R: Starts>(&self, rules: &mut R) -> Start {
                self.0.start(rules)
            }

            fn gram(&self, rules: &mut Rules) -> Gram {
                self.0.gram(rules)
            }
        }

        impl<S, A: ShapeRead<S>> ShapeRead<S> for $shape<A> {
            fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
                self.0.read(cur)
            }
        }

        impl<S, A: Write<S>> Write<S> for $shape<A> {
            fn write(&self, $value: &A::Out, $out: &mut Printer<'_, S>) {
                let $inner = &self.0;
                $write;
            }
        }
    )*};
}

layout! {
    Rowed: |inner, value, out| out.row(|out| inner.write(value, out));
    Turn: |inner, value, out| {
        out.turn();
        inner.write(value, out);
    };
}

/// A shape, or the value `or` where it does not stand. The value `or` is
/// written as nothing, so it has one text.
#[derive(Clone, Debug)]
pub(crate) struct OrElse<A: Shape>(A, A::Out);

impl<A: Shape> Shape for OrElse<A> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for OrElse<A>
where
    A::Out: Clone,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for OrElse<A>
where
    A::Out: PartialEq,
{
    fn write(&self, value: &A::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// A shape or nothing, and no second one after it: `a = b = c` is told
/// that a comparison stands between two operands.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Single<A>(A);

impl<A: Shape> Shape for Single<A> {
    type Out = Option<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Single<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Single<A> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// What a second operator is told at a level that takes one.
pub(crate) const ONE_OPERATOR: &str = "an operator of this level stands between two operands \
                                       and no more: parentheses say which two";

impl<A: Shape> Shape for &A {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for &A {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for &A {
    fn write(&self, value: &A::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

/// An arm of a derived [`Choice`](crate::Choice), which reads as the
/// variant's type. A mistyped arm is reported at the arm.
#[doc(hidden)]
pub(crate) const fn arm<S, O, A: ShapeRead<S, Out = O> + Write<S>>(arm: A) -> A {
    todo!()
}

/// Declares an entry: a named rule of a grammar and the shape that reads it.
///
/// ```ignore
/// rule! {
///     /// An expression.
///     pub ExprRule in Store = "EXPR": Id<Expr> => PrimShape.chain(SuffixShape)
/// }
/// ```
macro_rules! rule {
    ($(#[$meta:meta])* $vis:vis $name:ident in $store:ty = $text:literal: $out:ty => $shape:expr) => {
        $(#[$meta])*
        $vis struct $name;

        impl $crate::Entry for $name {
            type Store = $store;
            type Out = $out;
            const NAME: &'static str = $text;

            fn shape() -> impl $crate::ShapeRead<$store, Out = $out> + $crate::Write<$store> {
                $shape
            }
        }
    };
}
pub(crate) use rule;
