//! The shapes of an expression's levels, read from the one operator table:
//! a token read as a value of a closed table, the infix operators of one
//! level between operands, and the prefix operators of one level before
//! one. A grammar names each level as a rule whose operand is the next
//! tighter rule, so its text shows the levels.
//!
//! A level writes a node that is an operator of its own level and gives
//! every other node to its operand. A node no level takes reaches the
//! tightest rule, whose tree type writes it between its group marks. So
//! parentheses stand exactly where the tree needs them, and the tree
//! holds no node for them.

use std::marker::PhantomData;

use fair_lang_base::Reported;

use crate::cursor::{Cursor, Mark};
use crate::ops::{AssocReading, InfixOp, Level, OnAssoc, PrefixOp, assoc};
use crate::print::Printer;
use crate::rules::{Gram, Part, Rules, Start, Starts};
use crate::shape::{Compose, Entry, Hole, Lit, ONE_OPERATOR, OrElse, Seq, Shape, ShapeRead, Write};
use crate::tree::Origin;

/// A value the language writes as one fixed token: an operator, a
/// quantifier, a grade or a mark.
pub trait Spelling {
    /// How the value is written.
    fn spelling(self) -> &'static str;
}

impl<T: Tokens> Spelling for T {
    fn spelling(self) -> &'static str {
        self.lit().spelling()
    }
}

impl Spelling for crate::Punct {
    fn spelling(self) -> &'static str {
        self.into_str()
    }
}
/// A closed table of values that are each one token: the operators, and a
/// language's own lists of keywords, as its grades.
pub(crate) trait Tokens: Copy + PartialEq + 'static {
    /// Every value.
    const ALL: &'static [Self];

    /// The token that spells the value.
    fn lit(self) -> Lit;

    /// The shape that reads any one of them.
    #[must_use]
    fn any() -> OneOf<Self> {
        OneOf::among(Self::ALL)
    }

    /// The shape that reads any one of them but `value`, which stands
    /// where none is written and so is never written.
    #[must_use]
    fn implied(value: Self) -> OrElse<OneOf<Self>> {
        OneOf(Self::ALL, Some(value)).or(value)
    }
}

/// The keywords are a table too: each is the token that spells it.
impl Tokens for crate::Kw {
    const ALL: &'static [crate::Kw] = <crate::Kw as strum::VariantArray>::VARIANTS;

    fn lit(self) -> Lit {
        Lit::kw(self)
    }
}

/// One token of a table, read as the table's value for it, from a list of
/// values with one left out where one is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OneOf<O: 'static>(&'static [O], Option<O>);

impl<O: Tokens> OneOf<O> {
    /// The shape that reads any one of `values`.
    #[must_use]
    pub(crate) const fn among(values: &'static [O]) -> OneOf<O> {
        OneOf(values, None)
    }

    /// The values it reads.
    fn values(&self) -> impl Iterator<Item = &O> {
        self.0.iter().filter(|value| Some(**value) != self.1)
    }
}

impl<O: Tokens> Shape for OneOf<O> {
    type Out = O;

    fn start<R: Starts>(&self, _: &mut R) -> Start {
        let token = |value: &O| Start::token(value.lit().class());
        let none = Start::default();
        self.values().map(token).fold(none, Start::or)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let token = |value: &O| Part::of(&value.lit(), rules);
        Gram::Choice(self.values().map(token).collect())
    }
}

impl<S, O: Tokens> ShapeRead<S> for OneOf<O> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<O, Reported> {
        let next = cur.peek();
        let found = self
            .values()
            .find(|value| Some(value.lit().class()) == next);
        match found {
            Some(value) => cur.take(value.lit().class()).map(|_| *value),
            None => Err(cur.miss(cur.first(self))),
        }
    }
}

impl<S, O: Tokens> Write<S> for OneOf<O> {
    fn write(&self, value: &O, out: &mut Printer<'_, S>) {
        Write::<S>::write(&value.lit(), &(), out);
    }
}

/// Declares an enum that is a closed list of keywords or marks, and its
/// [`Tokens`], so one token reads as a value of it.
///
/// ```ignore
/// tokens! {
///     /// How strongly a rule binds.
///     #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
///     pub enum Grade {
///         Must = Kw(Must),
///         Should = Kw(Should),
///         May = Kw(May),
///     }
/// }
/// ```
///
/// `impl E { [V(Inner::A)] = Sym(..), … }` gives the [`Tokens`] of an enum
/// declared with its groups, one row per value by its path.
macro_rules! tokens {
    (
        impl $name:ident {
            $( [$($path:tt)+] = $class:ident($token:ident), )*
        }
    ) => {
        impl $crate::Tokens for $name {
            const ALL: &'static [$name] = &[ $( $name::$($path)+, )* ];

            fn lit(self) -> $crate::Lit {
                match self {
                    $( $name::$($path)+ => $crate::Lit::from($crate::$class::$token), )*
                }
            }
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $class:ident($token:ident), )*
        } on $on:ident
    ) => {
        $(#[$meta])*
        $vis enum $name {
            $( $(#[$variant_meta])* $variant, )*
        }

        impl $crate::Tokens for $on {
            const ALL: &'static [$on] = &[ $( $on($name::$variant), )* ];

            fn lit(self) -> $crate::Lit {
                match self.0 {
                    $( $name::$variant => $crate::Lit::from($crate::$class::$token), )*
                }
            }
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $class:ident($token:ident), )*
        }
    ) => {
        $(#[$meta])*
        $vis enum $name {
            $( $(#[$variant_meta])* $variant, )*
        }

        impl $crate::Tokens for $name {
            const ALL: &'static [$name] = &[ $( $name::$variant, )* ];

            fn lit(self) -> $crate::Lit {
                match self {
                    $( $name::$variant => $crate::Lit::from($crate::$class::$token), )*
                }
            }
        }
    };
}
pub(crate) use tokens;

/// What a node is to the operator table.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Applied<N> {
    /// An infix operator between two operands.
    Infix(N, InfixOp, N),
    /// A prefix operator before its operand.
    Prefix(PrefixOp, N),
    /// No operator of the table.
    Operand,
}

/// A node type the operators of the table apply to. `S` is the store of
/// its nodes.
pub(crate) trait Applies<S>: Copy {
    /// The node that is `op` between `left` and `right`, which came from `at`.
    fn infix(left: Self, op: InfixOp, right: Self, at: Origin, store: &mut S) -> Self;

    /// The node that is `op` before `of`, which came from `at`.
    fn prefix(op: PrefixOp, of: Self, at: Origin, store: &mut S) -> Self;

    /// What the node is to the operator table.
    fn applied(self, store: &S) -> Applied<Self>;
}

/// An operand and the infix operators of one level between operands. A
/// level that groups left or right takes any number of operators, and one
/// that groups neither way takes one at most.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Binary<A> {
    operand: A,
    level: Level,
}

impl<A: Shape> Binary<A> {
    pub(crate) const fn new(operand: A, level: Level) -> Binary<A> {
        Binary { operand, level }
    }

    const fn ops(&self) -> OneOf<InfixOp> {
        OneOf::among(InfixOp::at(self.level))
    }

    /// The node as an operator of this level and its two operands.
    fn taken<S>(&self, node: A::Out, store: &S) -> Option<(A::Out, InfixOp, A::Out)>
    where
        A::Out: Applies<S>,
    {
        let Applied::Infix(left, op, right) = node.applied(store) else {
            return None;
        };
        (op.level() == self.level).then_some((left, op, right))
    }
}

impl<A: Shape> Shape for Binary<A> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.operand.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let start = self.ops().start(rules);
        let op = Box::new(Part::of(&self.ops(), rules));
        let right = Box::new(Part::of(&self.operand, rules));
        let more = Box::new(Part::new(start, Gram::Seq(op, right)));
        let more = if self.level.assoc().repeats() {
            Gram::Rep(more)
        } else {
            Gram::Opt(more)
        };
        Gram::Seq(
            Box::new(Part::of(&self.operand, rules)),
            Box::new(Part::new(start.optional(), more)),
        )
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Binary<A>
where
    A::Out: Applies<S>,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        let mark = cur.mark();
        let first = self.operand.read(cur)?;
        self.row(first, mark, cur)
    }
}

impl<A: Shape> Binary<A> {
    /// Reads the operators of the level and their operands after `first`,
    /// the operand read from `mark`.
    fn row<S>(&self, first: A::Out, mark: Mark, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported>
    where
        A: ShapeRead<S>,
        A::Out: Applies<S>,
    {
        let mut row = RowRead {
            binary: self,
            first,
            mark,
            cur,
        };
        self.level.assoc().visit(&mut row)
    }
}

/// The read of a level's row after its first operand, which was read from
/// `mark`, by how the level groups.
struct RowRead<'b, 'c, 't, A: Shape, S> {
    binary: &'b Binary<A>,
    first: A::Out,
    mark: Mark,
    cur: &'c mut Cursor<'t, S>,
}

impl<A: Shape, S> AssocReading for RowRead<'_, '_, '_, A, S> {
    type Out = Result<A::Out, Reported>;
}

impl<A: ShapeRead<S>, S> OnAssoc<assoc::Left> for RowRead<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Left) -> Self::Out {
        let (ops, cur) = (self.binary.ops(), &mut *self.cur);
        let mut node = self.first;
        while cur.starts(&ops) {
            cur.step()?;
            let op = ops.read(cur)?;
            let right = self.binary.operand.read(cur)?;
            node = A::Out::infix(node, op, right, cur.since(self.mark), cur.store());
        }
        Ok(node)
    }
}

impl<A: ShapeRead<S>, S> OnAssoc<assoc::Neither> for RowRead<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Neither) -> Self::Out {
        let (ops, cur) = (self.binary.ops(), &mut *self.cur);
        let mut node = self.first;
        if cur.starts(&ops) {
            let op = ops.read(cur)?;
            let right = self.binary.operand.read(cur)?;
            node = A::Out::infix(node, op, right, cur.since(self.mark), cur.store());
        }
        if cur.starts(&ops) {
            return Err(cur.stop(ONE_OPERATOR));
        }
        Ok(node)
    }
}

impl<A: ShapeRead<S>, S> OnAssoc<assoc::Right> for RowRead<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Right) -> Self::Out {
        let (ops, cur) = (self.binary.ops(), &mut *self.cur);
        let mut node = self.first;
        // Each operand but the last, with where it starts and the
        // operator after it.
        let mut lefts = Vec::new();
        let mut from = self.mark;
        while cur.starts(&ops) {
            cur.step()?;
            let op = ops.read(cur)?;
            lefts.push((from, node, op));
            from = cur.mark();
            node = self.binary.operand.read(cur)?;
        }
        for (from, left, op) in lefts.into_iter().rev() {
            node = A::Out::infix(left, op, node, cur.since(from), cur.store());
        }
        Ok(node)
    }
}

impl<S, A: Write<S>> Write<S> for Binary<A>
where
    A::Out: Applies<S>,
{
    fn write(&self, node: &A::Out, out: &mut Printer<'_, S>) {
        if self.taken(*node, out.store()).is_some() {
            // The operands are the parts of a row, each after the first
            // with its operator before it.
            out.row(|out| self.operands(*node, out));
        } else {
            self.operand.write(node, out);
        }
    }
}

impl<A: Shape> Binary<A> {
    /// Writes `node`, an operator of the level, as its row of operands.
    fn operands<S>(&self, node: A::Out, out: &mut Printer<'_, S>)
    where
        A: Write<S>,
        A::Out: Applies<S>,
    {
        // A row is unwound on the side the level groups by, in a loop. An
        // operand that is a row of this level on the other side goes to
        // the operand's shape, which writes it in a group.
        let mut operands = Operands {
            binary: self,
            node,
            out,
        };
        self.level.assoc().visit(&mut operands);
    }
}

/// The writing of `node`, an operator of the level, as its row of
/// operands, by how the level groups.
struct Operands<'b, 'o, 's, A: Shape, S> {
    binary: &'b Binary<A>,
    node: A::Out,
    out: &'o mut Printer<'s, S>,
}

impl<A: Shape, S> AssocReading for Operands<'_, '_, '_, A, S> {
    type Out = ();
}

impl<A: Write<S>, S> OnAssoc<assoc::Left> for Operands<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Left) {
        let (binary, out) = (self.binary, &mut *self.out);
        let (ops, store) = (binary.ops(), out.store());
        let mut at = self.node;
        let mut rest = Vec::new();
        while let Some((left, op, right)) = binary.taken(at, store) {
            if !out.holds(rest.len()) {
                return;
            }
            rest.push((op, right));
            at = left;
        }
        binary.operand.write(&at, out);
        for (op, right) in rest.iter().rev() {
            if !out.step() {
                return;
            }
            out.turn();
            ops.write(op, out);
            binary.operand.write(right, out);
        }
    }
}

impl<A: Write<S>, S> OnAssoc<assoc::Right> for Operands<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Right) {
        let (binary, out) = (self.binary, &mut *self.out);
        let (ops, store) = (binary.ops(), out.store());
        let mut at = self.node;
        while let Some((left, op, right)) = binary.taken(at, store) {
            binary.operand.write(&left, out);
            if !out.step() {
                return;
            }
            out.turn();
            ops.write(&op, out);
            at = right;
        }
        binary.operand.write(&at, out);
    }
}

impl<A: Write<S>, S> OnAssoc<assoc::Neither> for Operands<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Neither) {
        let (binary, out) = (self.binary, &mut *self.out);
        let (ops, store) = (binary.ops(), out.store());
        if let Some((left, op, right)) = binary.taken(self.node, store) {
            binary.operand.write(&left, out);
            out.turn();
            ops.write(&op, out);
            binary.operand.write(&right, out);
        }
    }
}

/// An operand and then a row of the infix operators of one of two levels.
/// The two do not mix: `a ∧ b ∨ c` does not read, so no reading rests on
/// which of the two binds tighter, and a row of one as an operand of the
/// other is written between parentheses.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Unmixed<A> {
    operand: A,
    levels: [Level; 2],
}

impl<A: Shape> Unmixed<A> {
    pub(crate) const fn new(operand: A, levels: [Level; 2]) -> Unmixed<A> {
        Unmixed { operand, levels }
    }

    fn rows(&self) -> [Binary<&A>; 2] {
        self.levels.map(|level| Binary::new(&self.operand, level))
    }
}

impl<A: Shape> Shape for Unmixed<A> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.operand.start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let row = |row: &Binary<&A>, rules: &mut Rules| {
            let more = Seq(row.ops(), &self.operand);
            Part::of(&Seq(&more, crate::shape::Rep(&more)), rules)
        };
        let [one, other] = self.rows();
        let rows = Gram::Choice(vec![row(&one, rules), row(&other, rules)]);
        let start = one.ops().start(rules).or(other.ops().start(rules));
        let rows = Gram::Opt(Box::new(Part::new(start, rows)));
        Gram::Seq(
            Box::new(Part::of(&self.operand, rules)),
            Box::new(Part::new(start.optional(), rows)),
        )
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Unmixed<A>
where
    A::Out: Applies<S>,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        let mark = cur.mark();
        let first = self.operand.read(cur)?;
        let rows = self.rows();
        let Some(row) = rows.iter().find(|row| cur.starts(&row.ops())) else {
            return Ok(first);
        };
        let node = row.row(first, mark, cur)?;
        if rows.iter().any(|row| cur.starts(&row.ops())) {
            return Err(cur.stop(
                "these two operators do not mix in one row: parentheses say which is read first",
            ));
        }
        Ok(node)
    }
}

impl<S, A: Write<S>> Write<S> for Unmixed<A>
where
    A::Out: Applies<S>,
{
    fn write(&self, node: &A::Out, out: &mut Printer<'_, S>) {
        let rows = self.rows();
        match rows
            .iter()
            .find(|row| row.taken(*node, out.store()).is_some())
        {
            Some(row) => row.write(node, out),
            None => self.operand.write(node, out),
        }
    }
}

/// A prefix operator of one level and then the rule `E`, or the operand
/// where no such operator stands: `NEG = "-" NEG | POST`.
#[derive(Debug)]
pub(crate) struct Prefixed<A, E> {
    operand: A,
    level: Level,
    rule: PhantomData<fn() -> E>,
}

impl<A: Shape, E> Prefixed<A, E> {
    pub(crate) const fn new(operand: A, level: Level) -> Prefixed<A, E> {
        Prefixed {
            operand,
            level,
            rule: PhantomData,
        }
    }

    const fn ops(&self) -> OneOf<PrefixOp> {
        OneOf::among(PrefixOp::at(self.level))
    }
}

impl<A: Shape, E: Entry<Out = A::Out>> Shape for Prefixed<A, E> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        self.ops().start(rules).or(self.operand.start(rules))
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        let applied = Part::of(&Seq(self.ops(), Hole::<E>::new()), rules);
        Gram::Choice(vec![applied, Part::of(&self.operand, rules)])
    }
}

impl<S, A: ShapeRead<S>, E: Entry<Store = S, Out = A::Out>> ShapeRead<S> for Prefixed<A, E>
where
    A::Out: Applies<S>,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        let ops = self.ops();
        if !cur.starts(&ops) {
            return self.operand.read(cur);
        }
        let mark = cur.mark();
        let op = ops.read(cur)?;
        let of = Hole::<E>::new().read(cur)?;
        Ok(A::Out::prefix(op, of, cur.since(mark), cur.store()))
    }
}

impl<S, A: Write<S>, E: Entry<Store = S, Out = A::Out>> Write<S> for Prefixed<A, E>
where
    A::Out: Applies<S>,
{
    fn write(&self, node: &A::Out, out: &mut Printer<'_, S>) {
        if let Applied::Prefix(op, of) = node.applied(out.store())
            && op.level() == self.level
        {
            self.ops().write(&op, out);
            Hole::<E>::new().write(&of, out);
        } else {
            self.operand.write(node, out);
        }
    }
}
