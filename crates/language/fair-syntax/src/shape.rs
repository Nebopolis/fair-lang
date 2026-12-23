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
        some.unwrap_or_default()
    }

    fn pieces(&self, _: &S) -> Option<Vec<T>> {
        (!self.is_empty()).then(|| self.clone())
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
        Link(Linking::First(First(head)))
    }

    /// The link of the node `node` and the tail after it.
    pub(crate) const fn more(node: N, tail: T) -> Link<N, H, T> {
        Link(Linking::More(More(node, tail)))
    }

    /// What `with` reads the link as. It takes the link, so its parts
    /// move into what `with` builds.
    pub(crate) fn visit<W: LinkWalk<N, H, T> + ?Sized>(self, with: &mut W) -> W::Out {
        match self.0 {
            Linking::First(first) => with.on_link(first),
            Linking::More(more) => with.on_link(more),
        }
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
        Seq(self, next)
    }

    /// This, which reads as nothing, and then `next`, as `next`'s value.
    fn before<B: Shape>(self, next: B) -> Pre<Self, B>
    where
        Self: Shape<Out = ()>,
    {
        Pre(Seq(self, next))
    }

    /// This and then `next`, which reads as nothing, as this one's value.
    fn skip<B: Shape<Out = ()>>(self, next: B) -> Suf<Self, B> {
        Suf(Seq(self, next))
    }

    /// This or nothing.
    fn opt(self) -> Opt<Self> {
        Opt(self)
    }

    /// This any number of times.
    fn rep(self) -> Rep<Self> {
        Rep(self)
    }

    /// One or more of this with `mark` between each two.
    fn sep(self, mark: Lit) -> Sep<Self> {
        Sep(self, mark)
    }

    /// Any number of this, none too, with `mark` between each two.
    fn sep0(self, mark: Lit) -> Sep0<Self> {
        Sep0(Sep(self, mark))
    }

    /// Any number of this with `mark` between each two, where `end` may
    /// stand after the last one or alone: `a, b, etc`, `etc`, or nothing.
    fn sep_end<E: Shape>(self, mark: Lit, end: E) -> SepEnd<Self, E> {
        SepEnd(self, mark, end)
    }

    /// This, as the tree type `T` its parts build.
    fn is<T>(self) -> As<Self, T> {
        As(self, PhantomData)
    }

    /// This, kept as a node with where it came from and read as the
    /// node's id.
    fn kept(self) -> Kept<Self> {
        Kept(self)
    }

    /// This, with where it was read from, for a tree type that keeps
    /// the value as a node of an arena its other parts choose.
    fn placed(self) -> Placed<Self> {
        Placed(self)
    }

    /// This and then any number of `tail`, built into one node `N` a link
    /// at a time.
    fn chain<N, T: Shape>(self, tail: T) -> Chain<Self, T, N> {
        Chain(Seq(self, Rep(tail)), PhantomData)
    }

    /// This as a whole line with any number of lines of `under` under it.
    fn over<C: Shape>(self, under: C) -> Block<Self, C> {
        Block(self, under)
    }

    /// This and then `tail` as a whole line, or this as a whole line with
    /// one or more lines of `case` under it in the tail's place, and then
    /// any number of lines of `rest` under it.
    fn fork<A: Shape, C: Shape, R: Shape>(self, tail: A, case: C, rest: R) -> Fork<Self, A, C, R> {
        Fork {
            head: self,
            tail,
            case,
            rest,
        }
    }

    /// This and then one or more of `item` with `mark` between each two,
    /// as a whole line, or this as a whole line with each item on a line
    /// under it after `mark`, and then any number of lines of `rest`
    /// under it. The two layouts say the same.
    fn listed<I: Shape, R: Shape>(self, item: I, mark: Lit, rest: R) -> Listed<Self, I, R> {
        Listed {
            head: self,
            item,
            mark,
            rest,
        }
    }

    /// This as an item of a list between brackets, with the comments on
    /// lines of their own before it and the comment that ends its line.
    fn noted(self) -> Notes<Self> {
        Notes(self)
    }

    /// This as a row the printer may write a part to a line: what stands
    /// before the first [`Compose::turn`] in it, and then each turn.
    fn row(self) -> Rowed<Self> {
        Rowed(self)
    }

    /// This as the start of a part of the row it stands in.
    fn turn(self) -> Turn<Self> {
        Turn(self)
    }

    /// This, or the value `or` where it does not stand.
    fn or(self, or: Self::Out) -> OrElse<Self> {
        OrElse(self, or)
    }

    /// This or nothing, and no second one after it.
    fn single(self) -> Single<Self> {
        Single(self)
    }

    /// One or more of this with no mark between them.
    fn some(self) -> Some1<Self> {
        Some1(self)
    }

    /// This between `(` and `)`.
    fn parened(self) -> Suf<Pre<Lit, Self>, Lit> {
        Lit::sym(Punct::LParen)
            .before(self)
            .skip(Lit::sym(Punct::RParen))
    }

    /// This between `[` and `]`.
    fn bracketed(self) -> Suf<Pre<Lit, Self>, Lit> {
        Lit::sym(Punct::LBracket)
            .before(self)
            .skip(Lit::sym(Punct::RBracket))
    }

    /// This between `{` and `}`.
    fn braced(self) -> Suf<Pre<Lit, Self>, Lit> {
        Lit::sym(Punct::LBrace)
            .before(self)
            .skip(Lit::sym(Punct::RBrace))
    }

    /// This as the operand of the infix operators of `level`, which group
    /// as the level says.
    fn infix(self, level: Level) -> crate::climb::Binary<Self> {
        crate::climb::Binary::new(self, level)
    }

    /// This as the operand of a row of the infix operators of `one` level
    /// or of the `other`, which do not mix.
    fn unmixed(self, one: Level, other: Level) -> crate::climb::Unmixed<Self> {
        crate::climb::Unmixed::new(self, [one, other])
    }

    /// A prefix operator of `level` and then the rule `E`, or this where
    /// no such operator stands.
    fn prefix<E: Entry>(self, level: Level) -> crate::climb::Prefixed<Self, E> {
        crate::climb::Prefixed::new(self, level)
    }
}

impl<A: Shape> Compose for A {}

/// One keyword or one mark. It reads as nothing, since its spelling is all
/// it says.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lit(FixedSpelling);

impl From<Kw> for Lit {
    fn from(word: Kw) -> Lit {
        Lit::kw(word)
    }
}

impl From<Punct> for Lit {
    fn from(sym: Punct) -> Lit {
        Lit::sym(sym)
    }
}

impl Lit {
    /// The keyword `word`.
    #[must_use]
    pub(crate) const fn kw(word: Kw) -> Lit {
        Lit(FixedSpelling::Kw(word))
    }

    /// The mark `sym`.
    #[must_use]
    pub(crate) const fn sym(sym: Punct) -> Lit {
        Lit(FixedSpelling::Sym(sym))
    }

    /// The class of the one token it reads.
    #[must_use]
    pub(crate) const fn class(self) -> TokClass {
        TokClass::fixed(self.0)
    }

    /// How the token is spelled.
    #[must_use]
    pub(crate) const fn spelling(self) -> &'static str {
        self.0.spelling()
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
        for (at, item) in items.into_iter().enumerate() {
            if at > 0 {
                self.ends_item(out);
            }
            shape.write(item, out);
        }
    }

    /// Writes the mark where it ends an item of the list being written.
    fn ends_item<S>(self, out: &mut Printer<'_, S>) {
        self.write(&(), out);
        out.item();
    }
}

impl Shape for Lit {
    type Out = ();

    fn start<R: Starts>(&self, _: &mut R) -> Start {
        Start::token(self.class())
    }

    fn gram(&self, _: &mut Rules) -> Gram {
        Gram::Tok(self.class())
    }
}

impl<S> ShapeRead<S> for Lit {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<(), Reported> {
        cur.take(self.class()).map(|_| ())
    }
}

impl<S> Write<S> for Lit {
    fn write(&self, (): &(), out: &mut Printer<'_, S>) {
        out.put(self.class(), self.spelling());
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
        let token = |start: Start, class: &TokClass| start.or(Start::token(*class));
        L::READS.iter().fold(Start::default(), token)
    }

    fn gram(&self, _: &mut Rules) -> Gram {
        match L::READS {
            [class] => Gram::Tok(*class),
            classes => {
                let class = |class: &TokClass| Part::new(Start::token(*class), Gram::Tok(*class));
                Gram::Choice(classes.iter().map(class).collect())
            }
        }
    }
}

impl<S, L: Keeps<S>> ShapeRead<S> for Terminal<L> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<L::Node, Reported> {
        let mark = cur.mark();
        let token = cur.take_as(L::CLASS, L::token)?;
        let at = cur.since(mark);
        Ok(L::keep(token, at, cur.store()))
    }
}

impl<S, L: Keeps<S>> Write<S> for Terminal<L> {
    fn write(&self, node: &L::Node, out: &mut Printer<'_, S>) {
        L::put(node, out);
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
        tok.as_name()
    }
}

impl<S> Keeps<S> for NameLex {
    fn keep(name: &Name, _: Origin, _: &mut S) -> Name {
        name.clone()
    }

    fn put(name: &Name, out: &mut Printer<'_, S>) {
        out.put(TokClass::open(OpenClass::NAME), Spelled(name));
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
        tok.as_number()
    }
}

impl<S: Grows<Name>> Keeps<S> for NumberLex {
    fn keep(number: &NumLit, at: Origin, store: &mut S) -> Num {
        let unit = number.unit().clone();
        Num::new(
            number.value(),
            unit.map(|unit| store.nodes_mut().alloc(unit, at)),
        )
    }

    fn put(number: &Num, out: &mut Printer<'_, S>) {
        let number = spelled(number.value(), *number.unit(), out);
        out.put(number.class(), number);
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
        let number = tok.as_number()?;
        Some((number.value(), number.unit().as_ref()?))
    }
}

impl<S: Grows<Name>> Keeps<S> for QuantityLex {
    fn keep((value, unit): (Decimal, &Name), at: Origin, store: &mut S) -> Quantity {
        Quantity::new(value, store.nodes_mut().alloc(unit.clone(), at))
    }

    fn put(quantity: &Quantity, out: &mut Printer<'_, S>) {
        let number = spelled(quantity.value(), Some(*quantity.unit()), out);
        out.put(TokClass::open(OpenClass::QUANTITY), number);
    }
}

/// The one token that spells `value` of the unit `unit` names.
fn spelled<S: Grows<Name>>(value: Decimal, unit: Option<Id<Name>>, out: &Printer<'_, S>) -> NumLit {
    let unit = unit.map(|unit| out.store().nodes().get(unit).clone());
    NumLit::new(value, unit)
}

/// The name a line declares. It reads as [`Ident`] does and says to the
/// cursor that this is the line's name, so a head that fails after it
/// keeps the name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Declares;

impl Shape for Declares {
    type Out = Id<Name>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        Terminal(NameLex).start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Terminal(NameLex).gram(rules)
    }
}

impl<S: Grows<Name>> ShapeRead<S> for Declares {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Id<Name>, Reported> {
        let name = Ident.read(cur)?;
        cur.declare(name);
        Ok(name)
    }
}

impl<S: Grows<Name>> Write<S> for Declares {
    fn write(&self, id: &Id<Name>, out: &mut Printer<'_, S>) {
        Ident.write(id, out);
    }
}

/// Any name. Each name written is a node of its own, with where it came
/// from, and is read as that node's id.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ident;

impl Shape for Ident {
    type Out = Id<Name>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        Terminal(NameLex).start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Terminal(NameLex).gram(rules)
    }
}

impl<S: Grows<Name>> ShapeRead<S> for Ident {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Id<Name>, Reported> {
        Kept(Terminal(NameLex)).read(cur)
    }
}

impl<S: Grows<Name>> Write<S> for Ident {
    fn write(&self, id: &Id<Name>, out: &mut Printer<'_, S>) {
        Kept(Terminal(NameLex)).write(id, out);
    }
}

/// One shape and then another, read as the two values.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seq<A, B>(pub A, pub B);

impl<A: Shape, B: Shape> Shape for Seq<A, B> {
    type Out = (A::Out, B::Out);

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules).then(|| self.1.start(rules))
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let first = Part::of(&self.0, rules);
        Gram::Seq(Box::new(first), Box::new(Part::of(&self.1, rules)))
    }
}

impl<S, A: ShapeRead<S>, B: ShapeRead<S>> ShapeRead<S> for Seq<A, B> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        Ok((self.0.read(cur)?, self.1.read(cur)?))
    }
}

impl<S, A: Write<S>, B: Write<S>> Write<S> for Seq<A, B> {
    fn write(&self, (a, b): &Self::Out, out: &mut Printer<'_, S>) {
        self.0.write(a, out);
        self.1.write(b, out);
    }
}

/// A shape that reads as nothing and then another, read as the other's value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pre<A, B>(Seq<A, B>);

impl<A: Shape<Out = ()>, B: Shape> Shape for Pre<A, B> {
    type Out = B::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.0.gram(rules)
    }
}

impl<S, A: ShapeRead<S, Out = ()>, B: ShapeRead<S>> ShapeRead<S> for Pre<A, B> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<B::Out, Reported> {
        self.0.read(cur).map(|((), value)| value)
    }
}

impl<S, A: Write<S, Out = ()>, B: Write<S>> Write<S> for Pre<A, B> {
    fn write(&self, value: &B::Out, out: &mut Printer<'_, S>) {
        let Seq(mark, shape) = &self.0;
        mark.write(&(), out);
        shape.write(value, out);
    }
}

/// A shape and then one that reads as nothing, read as the first one's value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Suf<A, B>(Seq<A, B>);

impl<A: Shape, B: Shape<Out = ()>> Shape for Suf<A, B> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.0.gram(rules)
    }
}

impl<S, A: ShapeRead<S>, B: ShapeRead<S, Out = ()>> ShapeRead<S> for Suf<A, B> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        self.0.read(cur).map(|(value, ())| value)
    }
}

impl<S, A: Write<S>, B: Write<S, Out = ()>> Write<S> for Suf<A, B> {
    fn write(&self, value: &A::Out, out: &mut Printer<'_, S>) {
        let Seq(shape, mark) = &self.0;
        shape.write(value, out);
        mark.write(&(), out);
    }
}

/// A shape or nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opt<A>(pub A);

impl<A: Shape> Shape for Opt<A> {
    type Out = Option<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules).optional()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Gram::Opt(Box::new(Part::of(&self.0, rules)))
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Opt<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        if cur.starts(&self.0) {
            self.0.read(cur).map(Some)
        } else {
            Ok(None)
        }
    }
}

impl<S, A: Write<S>> Write<S> for Opt<A> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        if let Some(value) = value {
            self.0.write(value, out);
        }
    }
}

/// A shape any number of times.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rep<A>(pub A);

impl<A: Shape> Shape for Rep<A> {
    type Out = Vec<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules).optional()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Gram::Rep(Box::new(Part::of(&self.0, rules)))
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Rep<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let first = cur.first(&self.0);
        let mut values = Vec::new();
        while cur.at(first) {
            values.push(self.0.read(cur)?);
        }
        Ok(values)
    }
}

impl<S, A: Write<S>> Write<S> for Rep<A> {
    fn write(&self, values: &Self::Out, out: &mut Printer<'_, S>) {
        for value in values {
            self.0.write(value, out);
        }
    }
}

/// One or more of a shape with no mark between them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Some1<A>(A);

impl<A: Shape> Shape for Some1<A> {
    type Out = Many<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Seq(&self.0, Rep(&self.0)).gram(rules)
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Some1<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let (first, rest) = Seq(&self.0, Rep(&self.0)).read(cur)?;
        Ok(Many { first, rest })
    }
}

impl<S, A: Write<S>> Write<S> for Some1<A> {
    fn write(&self, items: &Self::Out, out: &mut Printer<'_, S>) {
        for item in items.iter() {
            self.0.write(item, out);
        }
    }
}

/// One or more of a shape with a mark between each two.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sep<A>(pub A, pub Lit);

impl<A: Shape> Shape for Sep<A> {
    type Out = Many<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Gram::List {
            item: Box::new(Part::of(&self.0, rules)),
            sep: self.1.class(),
            end: None,
        }
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Sep<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let first = self.0.read(cur)?;
        let mut rest = Vec::new();
        while cur.starts(&self.1) {
            self.1.read(cur)?;
            rest.push(self.0.read(cur)?);
        }
        Ok(Many { first, rest })
    }
}

impl<S, A: Write<S>> Write<S> for Sep<A> {
    fn write(&self, items: &Self::Out, out: &mut Printer<'_, S>) {
        out.list(|out| self.1.between(&self.0, items.iter(), out));
    }
}

/// Any number of a shape, none too, with a mark between each two.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sep0<A>(Sep<A>);

impl<A: Shape> Shape for Sep0<A> {
    type Out = Vec<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules).optional()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Gram::Opt(Box::new(Part::of(&self.0, rules)))
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Sep0<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        if !cur.starts(&self.0) {
            return Ok(Vec::new());
        }
        let Many { first, mut rest } = self.0.read(cur)?;
        rest.insert(0, first);
        Ok(rest)
    }
}

impl<S, A: Write<S>> Write<S> for Sep0<A> {
    fn write(&self, items: &Self::Out, out: &mut Printer<'_, S>) {
        let Sep(item, mark) = &self.0;
        out.list(|out| mark.between(item, items, out));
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
        self.0.start(rules).or(self.2.start(rules)).optional()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let item = Box::new(Part::of(&self.0, rules));
        let list = Gram::List {
            item,
            sep: self.1.class(),
            end: Some(Box::new(Part::of(&self.2, rules))),
        };
        let start = self.0.start(rules).or(self.2.start(rules));
        Gram::Opt(Box::new(Part::new(start, list)))
    }
}

impl<S, A: ShapeRead<S>, E: ShapeRead<S>> ShapeRead<S> for SepEnd<A, E> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let mut items = Vec::new();
        if !cur.starts(&self.0) && !cur.starts(&self.2) {
            return Ok((items, None));
        }
        loop {
            if cur.starts(&self.2) {
                return Ok((items, Some(self.2.read(cur)?)));
            }
            items.push(self.0.read(cur)?);
            if !cur.starts(&self.1) {
                return Ok((items, None));
            }
            self.1.read(cur)?;
        }
    }
}

impl<S, A: Write<S>, E: Write<S>> Write<S> for SepEnd<A, E> {
    fn write(&self, (items, end): &Self::Out, out: &mut Printer<'_, S>) {
        out.list(|out| {
            self.1.between(&self.0, items, out);
            if let Some(end) = end {
                if !items.is_empty() {
                    self.1.ends_item(out);
                }
                self.2.write(end, out);
            }
        });
    }
}

/// A shape read as the tree type its parts build.
#[derive(Debug)]
pub(crate) struct As<A, T>(A, PhantomData<fn() -> T>);

impl<A: Shape, T> Shape for As<A, T> {
    type Out = T;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.0.gram(rules)
    }
}

impl<S, A: ShapeRead<S>, T: Build<S, A::Out>> ShapeRead<S> for As<A, T> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<T, Reported> {
        let mark = cur.mark();
        let parts = self.0.read(cur)?;
        let at = cur.since(mark);
        Ok(T::build(parts, at, cur.store()))
    }
}

impl<S, A: Write<S>, T: Build<S, A::Out>> Write<S> for As<A, T> {
    fn write(&self, value: &T, out: &mut Printer<'_, S>) {
        self.0.write(&value.pieces(out.store()), out);
    }
}

/// A shape whose value is kept as a node, with where it came from, and
/// read as the node's id.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kept<A>(pub A);

impl<A: Shape> Shape for Kept<A> {
    type Out = Id<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.0.gram(rules)
    }
}

impl<S: Grows<A::Out>, A: ShapeRead<S>> ShapeRead<S> for Kept<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let mark = cur.mark();
        let node = self.0.read(cur)?;
        let at = cur.since(mark);
        Ok(cur.store().nodes_mut().alloc(node, at))
    }
}

impl<S: Grows<A::Out>, A: Write<S>> Write<S> for Kept<A> {
    fn write(&self, id: &Self::Out, out: &mut Printer<'_, S>) {
        self.0.write(out.store().nodes().get(*id), out);
    }
}

/// A shape read as its value and where the value came from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed<A>(pub A);

impl<A: Shape> Shape for Placed<A> {
    type Out = (A::Out, Origin);

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.0.gram(rules)
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Placed<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let mark = cur.mark();
        let value = self.0.read(cur)?;
        Ok((value, cur.since(mark)))
    }
}

impl<S, A: Write<S>> Write<S> for Placed<A> {
    fn write(&self, (value, _): &Self::Out, out: &mut Printer<'_, S>) {
        self.0.write(value, out);
    }
}

/// The rule of the entry `E`, read where the hole stands.
#[derive(Debug)]
pub(crate) struct Hole<E>(PhantomData<fn() -> E>);

impl<E> Hole<E> {
    /// The hole that reads the entry `E`.
    #[must_use]
    pub(crate) const fn new() -> Hole<E> {
        Hole(PhantomData)
    }
}

impl<E> Default for Hole<E> {
    fn default() -> Hole<E> {
        Hole::new()
    }
}

impl<E: Entry> Shape for Hole<E> {
    type Out = E::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        rules.rule::<E>()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        rules.described::<E>()
    }
}

impl<E: Entry> ShapeRead<E::Store> for Hole<E> {
    fn read(&self, cur: &mut Cursor<'_, E::Store>) -> Result<E::Out, Reported> {
        cur.nested(|cur| E::shape().read(cur))
    }
}

impl<E: Entry> Write<E::Store> for Hole<E> {
    fn write(&self, value: &E::Out, out: &mut Printer<'_, E::Store>) {
        out.nested(|out| E::shape().write(value, out));
    }
}

/// A head and then any number of tails, built into one node `N` a link at
/// a time: `f`, then `f(a)`, then `f(a).b`.
#[derive(Debug)]
pub(crate) struct Chain<H, T, N>(Seq<H, Rep<T>>, PhantomData<fn() -> N>);

impl<H: Shape, T: Shape, N> Shape for Chain<H, T, N> {
    type Out = N;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.0.gram(rules)
    }
}

impl<S, H: ShapeRead<S>, T: ShapeRead<S>, N: Build<S, Link<N, H::Out, T::Out>>> ShapeRead<S>
    for Chain<H, T, N>
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<N, Reported> {
        let Seq(head, Rep(tail)) = &self.0;
        let mark = cur.mark();
        let head = head.read(cur)?;
        let at = cur.since(mark);
        let mut node = N::build(Link::first(head), at, cur.store());
        let first = cur.first(tail);
        while cur.at(first) {
            cur.step()?;
            let tail = tail.read(cur)?;
            let at = cur.since(mark);
            node = N::build(Link::more(node, tail), at, cur.store());
        }
        Ok(node)
    }
}

impl<S, H: Write<S>, T: Write<S>, N: Build<S, Link<N, H::Out, T::Out>>> Write<S>
    for Chain<H, T, N>
{
    fn write(&self, node: &N, out: &mut Printer<'_, S>) {
        let Seq(head, Rep(tail)) = &self.0;
        let store = out.store();
        let mut unwound = Unwound {
            out: &mut *out,
            store,
            tails: Vec::new(),
            head: PhantomData,
        };
        let Some(first) = node.pieces(store).visit(&mut unwound) else {
            return;
        };
        let tails = unwound.tails;
        head.write(&first, out);
        for last in tails.iter().rev() {
            if !out.step() {
                return;
            }
            tail.write(last, out);
        }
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
        Some(head)
    }
}

impl<S, N: Build<S, Link<N, H, T>>, H, T> OnLink<More<N, T>> for Unwound<'_, '_, S, N, H, T> {
    fn on_link(&mut self, More(before, last): More<N, T>) -> Option<H> {
        if !self.out.holds(self.tails.len()) {
            return None;
        }
        self.tails.push(last);
        before.pieces(self.store).visit(self)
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
        Start {
            first: self.0.start(rules).first,
            nullable: false,
        }
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let head = Box::new(Part::of(&self.0, rules));
        Gram::Block {
            head,
            under: Box::new(Part::of(&self.1, rules)),
        }
    }
}

impl<S, H: ShapeRead<S>, C: ShapeRead<S>> ShapeRead<S> for Block<H, C> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let head = self.0.read(cur).and_then(|head| cur.end().map(|()| head));
        let head = head.map_err(|why| cur.failed(why));
        cur.skip_rest();
        Ok(Over {
            head,
            under: cur.under(&self.1),
        })
    }
}

impl<S, H: Write<S>, C: Write<S>> Write<S> for Block<H, C> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        match &value.head {
            Ok(head) => self.0.write(head, out),
            Err(failed) => out.fail(&failed.why),
        }
        out.under(&self.1, &value.under);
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
        let start = self.head.start(rules).then(|| self.tail.start(rules));
        Start {
            first: start.first,
            nullable: false,
        }
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let head = Box::new(Part::of(&self.head, rules));
        let tail = Box::new(Part::of(&self.tail, rules));
        let case = Box::new(Part::of(&self.case, rules));
        Gram::Fork {
            head,
            tail,
            case,
            rest: Box::new(Part::of(&self.rest, rules)),
        }
    }
}

impl<S, H: ShapeRead<S>, A: ShapeRead<S>, C: ShapeRead<S>, R: ShapeRead<S>> ShapeRead<S>
    for Fork<H, A, C, R>
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let head = self.head.read(cur);
        // Under a head that goes on to a tail, only a line that starts as
        // a case is one: any other is a line of the rest, with its own
        // error where it is none. Under a head that ends, every line up
        // to the rest is a case, and so is the first line where the tail
        // is not one that may be left out, so a damaged case is its own
        // error.
        let cases = if head.is_ok() && cur.end().is_err() {
            cur.under_until(&self.case, 0, |row| !row.starts(&self.case))
        } else {
            let least = usize::from(head.is_ok() && !cur.nullable(&self.tail));
            cur.under_until(&self.case, least, |row| row.starts(&self.rest))
        };
        let head = Forked(match (head, Many::from_vec(cases)) {
            (Err(why), cases) => {
                let cases = cases.map_or_default(Many::into_vec);
                Forks::Failed(cur.failed(why), cases)
            }
            (Ok(head), None) => {
                let tail = self.tail.read(cur);
                match tail.and_then(|tail| cur.end().map(|()| tail)) {
                    Ok(tail) => Forks::Line(head, tail),
                    Err(why) => Forks::Failed(cur.failed(why), Vec::new()),
                }
            }
            (Ok(head), Some(cases)) if cur.end().is_ok() => Forks::Under(head, cases),
            (Ok(_), Some(cases)) => {
                let why = cur.stop("a line with case lines under it ends here");
                Forks::Failed(cur.failed(why), cases.into_vec())
            }
        });
        cur.skip_rest();
        Ok(ForkOver {
            head,
            under: cur.under(&self.rest),
        })
    }
}

impl<S, H: Write<S>, A: Write<S>, C: Write<S>, R: Write<S>> Write<S> for Fork<H, A, C, R> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        match &value.head.0 {
            Forks::Line(head, tail) => {
                self.head.write(head, out);
                self.tail.write(tail, out);
            }
            Forks::Under(head, cases) => {
                self.head.write(head, out);
                out.under(&self.case, cases.iter());
            }
            Forks::Failed(failed, _) => out.fail(&failed.why),
        }
        out.under(&self.rest, &value.under);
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
        Fork {
            head: &self.head,
            tail: Sep(Placed(&self.item), self.mark),
            case: Pre(Seq(self.mark, &self.item)),
            rest: &self.rest,
        }
    }
}

impl<H: Shape, I: Shape, R: Shape> Shape for Listed<H, I, R> {
    type Out = ListOver<H::Out, I::Out, R::Out>;

    fn start<T: Starts>(&self, rules: &mut T) -> Start {
        self.fork().start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.fork().gram(rules)
    }
}

impl<S, H: ShapeRead<S>, I: ShapeRead<S>, R: ShapeRead<S>> ShapeRead<S> for Listed<H, I, R> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let ForkOver { head, under } = self.fork().read(cur)?;
        let head = match head.0 {
            // An item on the head's line is a line with no comment.
            Forks::Line(head, items) => {
                Listing::Items(head, items.map(|(is, at)| Line::read(is, at)))
            }
            Forks::Under(head, lines) => Listing::Items(head, lines),
            Forks::Failed(failed, lines) => Listing::Failed(failed, lines),
        };
        Ok(ListOver { head, under })
    }
}

impl<S, H: Write<S>, I: Write<S>, R: Write<S>> Write<S> for Listed<H, I, R> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        match &value.head {
            Listing::Items(head, lines) => {
                self.head.write(head, out);
                let items: Option<Vec<&I::Out>> = lines.iter().map(Line::alone).collect();
                let joined = items.is_some_and(|items| {
                    out.fitting(|out| self.mark.between(&self.item, items, out))
                });
                if !joined {
                    out.under(&self.fork().case, lines.iter());
                }
            }
            Listing::Failed(failed, _) => out.fail(&failed.why),
        }
        out.under(&self.rest, &value.under);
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
        tok.as_above()
    }
}

impl<S> Keeps<S> for AboveLex {
    fn keep(comment: &Comment, _: Origin, _: &mut S) -> Comment {
        comment.clone()
    }

    fn put(comment: &Comment, out: &mut Printer<'_, S>) {
        out.put(TokClass::open(OpenClass::ABOVE), comment);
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
        tok.as_beside()
    }
}

impl<S> Keeps<S> for BesideLex {
    fn keep(comment: &Comment, _: Origin, _: &mut S) -> Comment {
        comment.clone()
    }

    fn put(comment: &Comment, out: &mut Printer<'_, S>) {
        out.put(TokClass::open(OpenClass::BESIDE), comment);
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
        Seq(
            Seq(Rep(Terminal(AboveLex)), &self.0),
            Opt(Terminal(BesideLex)),
        )
    }
}

impl<A: Shape> Shape for Notes<A> {
    type Out = Noted<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.composed().start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        self.composed().gram(rules)
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Notes<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let ((before, is), comment) = self.composed().read(cur)?;
        Ok(Noted {
            before,
            is,
            comment,
        })
    }
}

impl<S, A: Write<S>> Write<S> for Notes<A> {
    fn write(&self, item: &Self::Out, out: &mut Printer<'_, S>) {
        let Seq(Seq(before, _), comment) = self.composed();
        before.write(&item.before, out);
        self.0.write(&item.is, out);
        comment.write(&item.comment, out);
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
        self.0.start(rules).optional()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Gram::Opt(Box::new(Part::of(&self.0, rules)))
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for OrElse<A>
where
    A::Out: Clone,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        if cur.starts(&self.0) {
            self.0.read(cur)
        } else {
            Ok(self.1.clone())
        }
    }
}

impl<S, A: Write<S>> Write<S> for OrElse<A>
where
    A::Out: PartialEq,
{
    fn write(&self, value: &A::Out, out: &mut Printer<'_, S>) {
        if *value != self.1 {
            self.0.write(value, out);
        }
    }
}

/// A shape or nothing, and no second one after it: `a = b = c` is told
/// that a comparison stands between two operands.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Single<A>(A);

impl<A: Shape> Shape for Single<A> {
    type Out = Option<A::Out>;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.0.start(rules).optional()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Gram::Opt(Box::new(Part::of(&self.0, rules)))
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Single<A> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Self::Out, Reported> {
        let read = Opt(&self.0).read(cur)?;
        if read.is_some() && cur.starts(&self.0) {
            return Err(cur.stop(ONE_OPERATOR));
        }
        Ok(read)
    }
}

impl<S, A: Write<S>> Write<S> for Single<A> {
    fn write(&self, value: &Self::Out, out: &mut Printer<'_, S>) {
        Opt(&self.0).write(value, out);
    }
}

/// What a second operator is told at a level that takes one.
pub(crate) const ONE_OPERATOR: &str = "an operator of this level stands between two operands \
                                       and no more: parentheses say which two";

impl<A: Shape> Shape for &A {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        (**self).start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        (**self).gram(rules)
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for &A {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        (**self).read(cur)
    }
}

impl<S, A: Write<S>> Write<S> for &A {
    fn write(&self, value: &A::Out, out: &mut Printer<'_, S>) {
        (**self).write(value, out);
    }
}

/// An arm of a derived [`Choice`](crate::Choice), which reads as the
/// variant's type. A mistyped arm is reported at the arm.
#[doc(hidden)]
pub(crate) const fn arm<S, O, A: ShapeRead<S, Out = O> + Write<S>>(arm: A) -> A {
    arm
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
