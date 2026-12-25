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
        todo!()
    }
}

impl Spelling for crate::Punct {
    fn spelling(self) -> &'static str {
        todo!()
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
        todo!()
    }

    /// The shape that reads any one of them but `value`, which stands
    /// where none is written and so is never written.
    #[must_use]
    fn implied(value: Self) -> OrElse<OneOf<Self>> {
        todo!()
    }
}

/// The keywords are a table too: each is the token that spells it.
impl Tokens for crate::Kw {
    const ALL: &'static [crate::Kw] = <crate::Kw as strum::VariantArray>::VARIANTS;

    fn lit(self) -> Lit {
        todo!()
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
        todo!()
    }

    /// The values it reads.
    fn values(&self) -> impl Iterator<Item = &O> {
        todo!()
    }
}

impl<O: Tokens> Shape for OneOf<O> {
    type Out = O;

    fn start<R: Starts>(&self, _: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, O: Tokens> ShapeRead<S> for OneOf<O> {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<O, Reported> {
        todo!()
    }
}

impl<S, O: Tokens> Write<S> for OneOf<O> {
    fn write(&self, value: &O, out: &mut Printer<'_, S>) {
        todo!()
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
        todo!()
    }

    const fn ops(&self) -> OneOf<InfixOp> {
        todo!()
    }

    /// The node as an operator of this level and its two operands.
    fn taken<S>(&self, node: A::Out, store: &S) -> Option<(A::Out, InfixOp, A::Out)>
    where
        A::Out: Applies<S>,
    {
        todo!()
    }
}

impl<A: Shape> Shape for Binary<A> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Binary<A>
where
    A::Out: Applies<S>,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        todo!()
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
        todo!()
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
        todo!()
    }
}

impl<A: ShapeRead<S>, S> OnAssoc<assoc::Neither> for RowRead<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Neither) -> Self::Out {
        todo!()
    }
}

impl<A: ShapeRead<S>, S> OnAssoc<assoc::Right> for RowRead<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Right) -> Self::Out {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Binary<A>
where
    A::Out: Applies<S>,
{
    fn write(&self, node: &A::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}

impl<A: Shape> Binary<A> {
    /// Writes `node`, an operator of the level, as its row of operands.
    fn operands<S>(&self, node: A::Out, out: &mut Printer<'_, S>)
    where
        A: Write<S>,
        A::Out: Applies<S>,
    {
        todo!()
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
        todo!()
    }
}

impl<A: Write<S>, S> OnAssoc<assoc::Right> for Operands<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Right) {
        todo!()
    }
}

impl<A: Write<S>, S> OnAssoc<assoc::Neither> for Operands<'_, '_, '_, A, S>
where
    A::Out: Applies<S>,
{
    fn on_assoc(&mut self, _: &assoc::Neither) {
        todo!()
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
        todo!()
    }

    fn rows(&self) -> [Binary<&A>; 2] {
        todo!()
    }
}

impl<A: Shape> Shape for Unmixed<A> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>> ShapeRead<S> for Unmixed<A>
where
    A::Out: Applies<S>,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>> Write<S> for Unmixed<A>
where
    A::Out: Applies<S>,
{
    fn write(&self, node: &A::Out, out: &mut Printer<'_, S>) {
        todo!()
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
        todo!()
    }

    const fn ops(&self) -> OneOf<PrefixOp> {
        todo!()
    }
}

impl<A: Shape, E: Entry<Out = A::Out>> Shape for Prefixed<A, E> {
    type Out = A::Out;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        todo!()
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        todo!()
    }
}

impl<S, A: ShapeRead<S>, E: Entry<Store = S, Out = A::Out>> ShapeRead<S> for Prefixed<A, E>
where
    A::Out: Applies<S>,
{
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<A::Out, Reported> {
        todo!()
    }
}

impl<S, A: Write<S>, E: Entry<Store = S, Out = A::Out>> Write<S> for Prefixed<A, E>
where
    A::Out: Applies<S>,
{
    fn write(&self, node: &A::Out, out: &mut Printer<'_, S>) {
        todo!()
    }
}
