//! The one table of operators: the levels from the loosest, how a row of
//! each level groups, and each operator's token. The shapes of an
//! expression's levels read and write by it. Each operator's enum is the
//! crate's, behind its public newtype: another crate reads an operator
//! through its fold.

use fair_base::Is;
use fair_lang_base::{Diagnosed, Leaf};

use crate::Kw;
use crate::climb::Tokens;
use crate::pattern::Truth;
use crate::shape::Lit;
use crate::token::Punct;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Is, fair_base::Visit)]
#[is(on = Assoc, markers, vis = "pub(crate)")]
#[visit(reading = AssocReading, all = AssocWalk, each = OnAssoc, vis = "pub(crate)")]
pub(crate) enum Grouping {
    /// `a + b + c` is `(a + b) + c`.
    Left,
    /// `a ⇒ b ⇒ c` is `a ⇒ (b ⇒ c)`.
    Right,
    /// The level takes one operator: `a = b = c` does not read. A level of
    /// prefix operators alone has no row to group.
    Neither,
}

/// How two operators of one level in a row group.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Assoc(pub(crate) Grouping);

impl Assoc {
    /// Whether a row may hold more than one operator.
    pub(crate) const fn repeats(self) -> bool {
        match self.0 {
            Grouping::Left | Grouping::Right => true,
            Grouping::Neither => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Is)]
#[is(on = InfixOp)]
pub(crate) enum Between {
    /// An operator of logic between two truths.
    #[is(built(from))]
    Logic(LogicOp),
    /// An operator of order in time between two truths.
    #[is(built(from))]
    Time(TimeOp),
    /// `=` or `≠`.
    #[is(built(from))]
    Eq(EqOp),
    /// `:=` or `:∈`.
    #[is(built(from))]
    Outcome(OutcomeOp),
    /// An operator of order between two numbers.
    #[is(built(from))]
    Order(OrderOp),
    /// `∈` or `∉`.
    #[is(built(from))]
    In(InOp),
    /// `⊆`.
    SubsetOf,
    /// `..`.
    Range,
    /// An operator of arithmetic between two numbers.
    #[is(built(from))]
    Arith(ArithOp),
    /// An operator between two sets.
    #[is(built(from))]
    Set(SetOp),
    /// `++`.
    Concat,
}

/// An operator between two operands, by what it means: each group is the
/// operator a later stage reads it as. Every operator but `..` is built,
/// for its spelling.
#[derive(Clone, Copy, Hash, Debug, Diagnosed)]
pub struct InfixOp(pub(crate) Between);

impl InfixOp {
    /// `∪`, which the grammar of a type builds.
    pub(crate) const UNION: InfixOp = InfixOp(Between::Set(SetOp(SetMaking::Union)));
    /// `∩`, which the grammar of a type builds.
    pub(crate) const INTER: InfixOp = InfixOp(Between::Set(SetOp(SetMaking::Inter)));
    /// `⇒`, which a made rule's claim builds.
    pub(crate) const IMPLIES: InfixOp = InfixOp(Between::Logic(LogicOp(Connective::Implies)));
    /// `=`, which a made rule's claim builds.
    pub(crate) const EQ: InfixOp = InfixOp(Between::Eq(EqOp(Equality::Eq)));
    /// `≠`, which a made rule's claim builds.
    pub(crate) const NE: InfixOp = InfixOp(Between::Eq(EqOp(Equality::Ne)));

    /// Whether it is `∧`.
    pub(crate) const fn is_and(self) -> bool {
        matches!(self.0, Between::Logic(LogicOp(Connective::And)))
    }

    /// Whether it is `⇒`.
    pub(crate) const fn is_implies(self) -> bool {
        matches!(self.0, Between::Logic(LogicOp(Connective::Implies)))
    }

    /// Whether it says what a call leaves or gives: `:=` or `:∈`.
    pub(crate) const fn is_outcome(self) -> bool {
        matches!(self.0, Between::Outcome(_))
    }

    /// Whether it is `∨`.
    pub(crate) const fn is_or(self) -> bool {
        matches!(self.0, Between::Logic(LogicOp(Connective::Or)))
    }

    /// Whether its right operand reads what an `is` on its left binds:
    /// `∧` and `⇒`.
    #[must_use]
    pub const fn scopes_right(self) -> bool {
        matches!(
            self.0,
            Between::Logic(LogicOp(Connective::And | Connective::Implies))
        )
    }

    /// The truth that leaves a row of the operator as its other operands say
    /// it: `true` for `∧` and `false` for `∨`.
    pub(crate) const fn neutral(self) -> Option<Truth> {
        if self.is_and() {
            Some(Truth::of(true))
        } else if self.is_or() {
            Some(Truth::of(false))
        } else {
            None
        }
    }

    /// An operator that takes the same operands and gives the same type, and
    /// says something else.
    pub(crate) const fn other(self) -> Option<InfixOp> {
        let other = match self.0 {
            Between::Logic(LogicOp(Connective::Implies)) => {
                Between::Logic(LogicOp(Connective::And))
            }
            Between::Logic(LogicOp(Connective::Iff)) => {
                Between::Logic(LogicOp(Connective::Implies))
            }
            Between::Eq(EqOp(Equality::Eq)) => Between::Eq(EqOp(Equality::Ne)),
            Between::Eq(EqOp(Equality::Ne)) => Between::Eq(EqOp(Equality::Eq)),
            Between::Order(OrderOp(Ordering::Lt)) => Between::Order(OrderOp(Ordering::Le)),
            Between::Order(OrderOp(Ordering::Le)) => Between::Order(OrderOp(Ordering::Lt)),
            Between::Order(OrderOp(Ordering::Gt)) => Between::Order(OrderOp(Ordering::Ge)),
            Between::Order(OrderOp(Ordering::Ge)) => Between::Order(OrderOp(Ordering::Gt)),
            Between::In(InOp(Membership::In)) => Between::In(InOp(Membership::NotIn)),
            Between::In(InOp(Membership::NotIn)) => Between::In(InOp(Membership::In)),
            Between::Arith(ArithOp(Arithmetic::Add)) => Between::Arith(ArithOp(Arithmetic::Sub)),
            Between::Arith(ArithOp(Arithmetic::Sub)) => Between::Arith(ArithOp(Arithmetic::Add)),
            Between::Set(SetOp(SetMaking::Union | SetMaking::Without)) => {
                Between::Set(SetOp(SetMaking::Inter))
            }
            Between::Set(SetOp(SetMaking::Inter)) => Between::Set(SetOp(SetMaking::Union)),
            Between::Logic(LogicOp(Connective::And | Connective::Or))
            | Between::Outcome(_)
            | Between::Time(_)
            | Between::SubsetOf
            | Between::Range
            | Between::Arith(ArithOp(Arithmetic::Mul | Arithmetic::Div))
            | Between::Concat => return None,
        };
        Some(InfixOp(other))
    }

    /// Whether it is `∪`, which joins the arms of a sum type.
    pub(crate) const fn is_union(self) -> bool {
        matches!(self.0, Between::Set(SetOp(SetMaking::Union)))
    }

    /// Whether it is `∩`, which meets two interfaces.
    pub(crate) const fn is_inter(self) -> bool {
        matches!(self.0, Between::Set(SetOp(SetMaking::Inter)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Is)]
#[is(on = PrefixOp)]
pub(crate) enum Prefixing {
    /// `¬`, which the show builds for its spelling.
    #[is(built = "pub(crate)")]
    Not,
    /// An operator over the states of a run.
    #[is(built(from))]
    Modal(ModalOp),
    /// The prefix `-`, which a made number below zero is written with.
    #[is(built = "pub(crate)")]
    Neg,
}

/// An operator before its one operand, which is read at the operator's
/// own level.
#[derive(Clone, Copy, Hash, Debug, Diagnosed)]
pub struct PrefixOp(pub(crate) Prefixing);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = LogicOp)]
pub(crate) enum Connective {
    /// `∧`, which elaboration builds.
    #[is(built = "pub(crate)")]
    And,
    /// `∨`.
    Or,
    /// `⇒`.
    Implies,
    /// `⇔`.
    Iff,
}

/// An operator of logic between two truth values.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct LogicOp(pub(crate) Connective);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = ModalOp)]
pub(crate) enum Modality {
    /// `□ P`: in every state.
    Always,
    /// `◇ P`: in some later state.
    Eventually,
    /// `once P`: in some earlier state.
    Once,
}

/// A modal operator over the states of a run, before its one operand.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct ModalOp(pub(crate) Modality);

/// An operator between what a call leaves or gives and what that becomes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub(crate) enum OutcomeOp {
    /// `x' := e`.
    Becomes,
    /// `x' :∈ T`: some value of `T`.
    BecomesIn,
}

/// An operator of order in time between two truths.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub(crate) enum TimeOp {
    /// `P before Q`.
    Before,
    /// `P until Q`.
    Until,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = EqOp)]
pub(crate) enum Equality {
    /// `=`.
    Eq,
    /// `≠`.
    Ne,
}

/// `=` or `≠`.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct EqOp(pub(crate) Equality);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = OrderOp)]
pub(crate) enum Ordering {
    /// `<`.
    Lt,
    /// `≤`.
    Le,
    /// `>`.
    Gt,
    /// `≥`.
    Ge,
}

/// An operator of order between two numbers.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct OrderOp(pub(crate) Ordering);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = InOp)]
pub(crate) enum Membership {
    /// `∈`.
    In,
    /// `∉`.
    NotIn,
}

/// `∈` or `∉`.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct InOp(pub(crate) Membership);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = ArithOp)]
pub(crate) enum Arithmetic {
    /// `+`.
    Add,
    /// `-`.
    Sub,
    /// `×`.
    Mul,
    /// `/`, which divides exactly.
    Div,
}

/// An operator of arithmetic over two numbers.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct ArithOp(pub(crate) Arithmetic);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = SetOp)]
pub(crate) enum SetMaking {
    /// `∪`.
    Union,
    /// `∩`.
    Inter,
    /// `∖`.
    Without,
}

/// An operator between two sets of one type.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub(crate) struct SetOp(pub(crate) SetMaking);

/// What a reader makes of each infix operator, one method per operator.
pub trait InfixFold {
    /// What the reader makes.
    type Out;
    /// `∧`.
    fn and(&mut self) -> Self::Out;
    /// `∨`.
    fn or(&mut self) -> Self::Out;
    /// `⇒`.
    fn implies(&mut self) -> Self::Out;
    /// `⇔`.
    fn iff(&mut self) -> Self::Out;
    /// `before`.
    fn before(&mut self) -> Self::Out;
    /// `until`.
    fn until(&mut self) -> Self::Out;
    /// `=`.
    fn eq(&mut self) -> Self::Out;
    /// `≠`.
    fn ne(&mut self) -> Self::Out;
    /// `:=`.
    fn becomes(&mut self) -> Self::Out;
    /// `:∈`.
    fn becomes_in(&mut self) -> Self::Out;
    /// `<`.
    fn lt(&mut self) -> Self::Out;
    /// `≤`.
    fn le(&mut self) -> Self::Out;
    /// `>`.
    fn gt(&mut self) -> Self::Out;
    /// `≥`.
    fn ge(&mut self) -> Self::Out;
    /// `∈`.
    fn in_(&mut self) -> Self::Out;
    /// `∉`.
    fn not_in(&mut self) -> Self::Out;
    /// `⊆`.
    fn subset(&mut self) -> Self::Out;
    /// `..`.
    fn range(&mut self) -> Self::Out;
    /// `+`.
    fn add(&mut self) -> Self::Out;
    /// `-` between two numbers.
    fn sub(&mut self) -> Self::Out;
    /// `×`.
    fn mul(&mut self) -> Self::Out;
    /// `/`.
    fn div(&mut self) -> Self::Out;
    /// `∪`.
    fn union(&mut self) -> Self::Out;
    /// `∩`.
    fn inter(&mut self) -> Self::Out;
    /// `∖`.
    fn without(&mut self) -> Self::Out;
    /// `++`.
    fn concat(&mut self) -> Self::Out;
}

impl InfixOp {
    /// What `with` makes of the operator.
    pub fn fold<F: InfixFold + ?Sized>(self, with: &mut F) -> F::Out {
        match self.0 {
            Between::Logic(LogicOp(Connective::And)) => with.and(),
            Between::Logic(LogicOp(Connective::Or)) => with.or(),
            Between::Logic(LogicOp(Connective::Implies)) => with.implies(),
            Between::Logic(LogicOp(Connective::Iff)) => with.iff(),
            Between::Time(TimeOp::Before) => with.before(),
            Between::Time(TimeOp::Until) => with.until(),
            Between::Eq(EqOp(Equality::Eq)) => with.eq(),
            Between::Eq(EqOp(Equality::Ne)) => with.ne(),
            Between::Outcome(OutcomeOp::Becomes) => with.becomes(),
            Between::Outcome(OutcomeOp::BecomesIn) => with.becomes_in(),
            Between::Order(OrderOp(Ordering::Lt)) => with.lt(),
            Between::Order(OrderOp(Ordering::Le)) => with.le(),
            Between::Order(OrderOp(Ordering::Gt)) => with.gt(),
            Between::Order(OrderOp(Ordering::Ge)) => with.ge(),
            Between::In(InOp(Membership::In)) => with.in_(),
            Between::In(InOp(Membership::NotIn)) => with.not_in(),
            Between::SubsetOf => with.subset(),
            Between::Range => with.range(),
            Between::Arith(ArithOp(Arithmetic::Add)) => with.add(),
            Between::Arith(ArithOp(Arithmetic::Sub)) => with.sub(),
            Between::Arith(ArithOp(Arithmetic::Mul)) => with.mul(),
            Between::Arith(ArithOp(Arithmetic::Div)) => with.div(),
            Between::Set(SetOp(SetMaking::Union)) => with.union(),
            Between::Set(SetOp(SetMaking::Inter)) => with.inter(),
            Between::Set(SetOp(SetMaking::Without)) => with.without(),
            Between::Concat => with.concat(),
        }
    }
}

/// What a reader makes of each prefix operator, one method per operator.
pub trait PrefixFold {
    /// What the reader makes.
    type Out;
    /// `¬`.
    fn not(&mut self) -> Self::Out;
    /// `□`.
    fn always(&mut self) -> Self::Out;
    /// `◇`.
    fn eventually(&mut self) -> Self::Out;
    /// `once`.
    fn once(&mut self) -> Self::Out;
    /// The prefix `-`.
    fn neg(&mut self) -> Self::Out;
}

impl PrefixOp {
    /// What `with` makes of the operator.
    pub fn fold<F: PrefixFold + ?Sized>(self, with: &mut F) -> F::Out {
        match self.0 {
            Prefixing::Not => with.not(),
            Prefixing::Modal(ModalOp(Modality::Always)) => with.always(),
            Prefixing::Modal(ModalOp(Modality::Eventually)) => with.eventually(),
            Prefixing::Modal(ModalOp(Modality::Once)) => with.once(),
            Prefixing::Neg => with.neg(),
        }
    }
}

impl Level {
    /// Whether it is the level of comparisons, which `is` shares.
    pub(crate) const fn is_cmp(self) -> bool {
        matches!(self.0, Tightness::Cmp)
    }
}

macro_rules! ops {
    ($(
        $(#[$doc:meta])*
        $level:ident, $assoc:ident {
            infix { $( [$($i:tt)+] = $ic:ident($it:ident), )* }
            prefix { $( [$($p:tt)+] = $pc:ident($pt:ident), )* }
        }
    )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Is)]
        #[is(on = Level)]
        pub(crate) enum Tightness {
            $( $(#[$doc])* #[is(built = "pub(crate)")] $level, )*
        }

        /// How tightly an operator binds, from the loosest. A `match` is
        /// looser than every level and a postfix form is tighter than
        /// every level.
        #[derive(Clone, Copy, Debug)]
        pub(crate) struct Level(pub(crate) Tightness);

        impl Level {
            /// How a row of the level's infix operators groups.
            #[must_use]
            pub(crate) const fn assoc(self) -> Assoc {
                match self.0 {
                    $( Tightness::$level => Assoc(Grouping::$assoc), )*
                }
            }
        }

        impl InfixOp {
            /// How tightly it binds.
            #[must_use]
            pub(crate) const fn level(self) -> Level {
                match self.0 {
                    $( $( Between::$($i)+ => Level(Tightness::$level), )* )*
                }
            }

            /// The infix operators of `level`.
            #[must_use]
            pub(crate) const fn at(level: Level) -> &'static [InfixOp] {
                match level.0 {
                    $( Tightness::$level => &[ $( InfixOp(Between::$($i)+), )* ], )*
                }
            }
        }

        impl Tokens for InfixOp {
            const ALL: &'static [InfixOp] = &[ $( $( InfixOp(Between::$($i)+), )* )* ];

            fn lit(self) -> Lit {
                match self.0 {
                    $( $( Between::$($i)+ => Lit::from($ic::$it), )* )*
                }
            }
        }

        impl PrefixOp {
            /// How tightly it binds.
            #[must_use]
            pub(crate) const fn level(self) -> Level {
                match self.0 {
                    $( $( Prefixing::$($p)+ => Level(Tightness::$level), )* )*
                }
            }

            /// The prefix operators of `level`.
            #[must_use]
            pub(crate) const fn at(level: Level) -> &'static [PrefixOp] {
                match level.0 {
                    $( Tightness::$level => &[ $( PrefixOp(Prefixing::$($p)+), )* ], )*
                }
            }
        }

        impl Tokens for PrefixOp {
            const ALL: &'static [PrefixOp] = &[ $( $( PrefixOp(Prefixing::$($p)+), )* )* ];

            fn lit(self) -> Lit {
                match self.0 {
                    $( $( Prefixing::$($p)+ => Lit::from($pc::$pt), )* )*
                }
            }
        }
    };
}

ops! {
    /// `⇒` and `⇔`.
    Impl, Right {
        infix {
            [Logic(LogicOp(Connective::Implies))] = Punct(Implies),
            [Logic(LogicOp(Connective::Iff))] = Punct(Iff),
        }
        prefix {}
    }
    /// `∨`.
    Or, Left {
        infix { [Logic(LogicOp(Connective::Or))] = Punct(Or), }
        prefix {}
    }
    /// `∧`.
    And, Left {
        infix { [Logic(LogicOp(Connective::And))] = Punct(And), }
        prefix {}
    }
    /// The prefix operators of logic and time. `◇≤` with its bound stands here.
    Not, Neither {
        infix {}
        prefix {
            [Not] = Punct(Not),
            [Modal(ModalOp(Modality::Always))] = Punct(Always),
            [Modal(ModalOp(Modality::Eventually))] = Punct(Eventually),
            [Modal(ModalOp(Modality::Once))] = Kw(Once),
        }
    }
    /// The comparisons. `is` with its pattern stands here.
    Cmp, Neither {
        infix {
            [Eq(EqOp(Equality::Eq))] = Punct(Eq),
            [Eq(EqOp(Equality::Ne))] = Punct(Ne),
            [Outcome(OutcomeOp::Becomes)] = Punct(Becomes),
            [Outcome(OutcomeOp::BecomesIn)] = Punct(BecomesIn),
            [Order(OrderOp(Ordering::Lt))] = Punct(Lt),
            [Order(OrderOp(Ordering::Le))] = Punct(Le),
            [Order(OrderOp(Ordering::Gt))] = Punct(Gt),
            [Order(OrderOp(Ordering::Ge))] = Punct(Ge),
            [In(InOp(Membership::In))] = Punct(In),
            [In(InOp(Membership::NotIn))] = Punct(NotIn),
            [SubsetOf] = Punct(SubsetOf),
            [Time(TimeOp::Before)] = Kw(Before),
            [Time(TimeOp::Until)] = Kw(Until),
        }
        prefix {}
    }
    /// `..`, between two sums: `0 .. n - 1` runs to `n - 1`.
    Range, Neither {
        infix { [Range] = Punct(Range), }
        prefix {}
    }
    /// Sums.
    Add, Left {
        infix {
            [Arith(ArithOp(Arithmetic::Add))] = Punct(Plus),
            [Arith(ArithOp(Arithmetic::Sub))] = Punct(Minus),
            [Set(SetOp(SetMaking::Union))] = Punct(Union),
            [Set(SetOp(SetMaking::Without))] = Punct(Without),
            [Concat] = Punct(Concat),
        }
        prefix {}
    }
    /// Products.
    Mul, Left {
        infix {
            [Arith(ArithOp(Arithmetic::Mul))] = Punct(Times),
            [Arith(ArithOp(Arithmetic::Div))] = Punct(Div),
            [Set(SetOp(SetMaking::Inter))] = Punct(Inter),
        }
        prefix {}
    }
    /// The prefix `-`.
    Neg, Neither {
        infix {}
        prefix { [Neg] = Punct(Minus), }
    }
}
