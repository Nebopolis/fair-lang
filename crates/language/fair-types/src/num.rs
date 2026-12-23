//! Numbers: the kinds of number, and the one table that says what each
//! operator gives for each pair of kinds. The stage that types an
//! expression reads it and writes no rule of its own.

use fair_lang_base::{Diagnosed, Leaf, Rational, Reported};

use crate::kind::{Base, NoVar, TyForm, TyId, TyVar, Types};
use crate::role::TypeRole;
use fair_names::marks::Role as _;
use fair_names::symbols::{Group as _, Symbols, UnitId};

mod unruled;

pub use unruled::NoRule;

/// Whether a type is one of numbers.
#[must_use]
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum NumType<V = NoVar> {
    /// Its values are numbers of this kind.
    Is(NumKind),
    /// Its values are no numbers.
    Not,
    /// It cannot be told here: the type is this variable.
    Open(V),
    /// The type is an error, which is reported already.
    Error(Reported),
}

impl<V: TyVar> Types<V> {
    /// The type of the numbers of `kind`.
    pub fn number(&mut self, kind: NumKind) -> TyId<V> {
        match kind {
            NumKind::Base(num) => self.base(Base::Num(num)),
            NumKind::Quantity(unit) => self.quantity(unit),
        }
    }

    /// Whether a value of `ty` is a number, and of which kind. A refined
    /// number is the number refined.
    pub fn num(&self, ty: TyId<V>) -> NumType<V> {
        match self.bare(ty) {
            TyForm::Var(var) => NumType::Open(var.0.clone()),
            TyForm::Error(why) => NumType::Error(why.0.clone()),
            TyForm::Quantity(unit) => NumType::Is(NumKind::Quantity(unit.0)),
            TyForm::Base(base) => match base.0.num() {
                Some(num) => NumType::Is(NumKind::Base(num)),
                None => NumType::Not,
            },
            TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_) => NumType::Not,
        }
    }
}

/// A type of numbers std's core declares.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum NumBase {
    /// `int`.
    Int,
    /// `ratio`.
    Ratio,
    /// `time`.
    Time,
    /// `duration`.
    Duration,
}

impl NumBase {
    /// Whether its values are whole.
    #[must_use]
    pub const fn whole(self) -> bool {
        match self {
            NumBase::Int => true,
            NumBase::Ratio | NumBase::Time | NumBase::Duration => false,
        }
    }

    /// Whether a value of it reads as one of `asked` that it is not: an
    /// int as a ratio.
    #[must_use]
    pub(crate) const fn widens_to(self, asked: NumBase) -> bool {
        matches!((self, asked), (NumBase::Int, NumBase::Ratio))
    }

    /// Whether `value` is one of its values.
    #[must_use]
    pub fn admits(self, value: &Rational) -> bool {
        match self {
            NumBase::Int => value.as_int().is_some(),
            NumBase::Ratio | NumBase::Time | NumBase::Duration => true,
        }
    }

    /// Which of its values are values of `asked`: each int is a ratio,
    /// and a ratio is an int where it is whole. A ratio, a time and a
    /// duration share no value, so neither does an int with a time or a
    /// duration.
    #[must_use]
    pub(crate) fn shares_values(self, asked: NumBase) -> Shared {
        match (self, asked) {
            (had, asked) if had == asked => Shared::Always,
            (NumBase::Int, NumBase::Ratio) => Shared::Always,
            (NumBase::Ratio, NumBase::Int) => Shared::Whole,
            (NumBase::Int | NumBase::Ratio | NumBase::Time | NumBase::Duration, _) => Shared::Never,
        }
    }
}

/// Which values of one base type are values of another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shared {
    /// None.
    Never,
    /// Those with no fraction.
    Whole,
    /// Each.
    Always,
}

impl Shared {
    /// The values shared with either of two types.
    #[must_use]
    pub const fn or(self, other: Shared) -> Shared {
        match (self, other) {
            (Shared::Always, _) | (_, Shared::Always) => Shared::Always,
            (Shared::Whole, _) | (_, Shared::Whole) => Shared::Whole,
            (Shared::Never, Shared::Never) => Shared::Never,
        }
    }
}

/// A kind of number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum NumKind {
    /// A number of a type of numbers std's core declares: a whole
    /// number, an exact fraction, which every int is, a span of time or
    /// a moment.
    Base(NumBase),
    /// A number of a unit, by the unit its unit counts in.
    Quantity(UnitId),
}

/// The kinds of number of std's core.
const INT: NumKind = NumKind::Base(NumBase::Int);
const RATIO: NumKind = NumKind::Base(NumBase::Ratio);
const DURATION: NumKind = NumKind::Base(NumBase::Duration);
const TIME: NumKind = NumKind::Base(NumBase::Time);

/// Kinds of number of std's core, as one pattern of [`NumKind`].
macro_rules! num {
    ($($kind:ident)|+) => {
        NumKind::Base($(NumBase::$kind)|+)
    };
}

impl NumKind {
    /// Its name, as a message says it: the type's name for a base, the unit
    /// cited by path for a quantity.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> fair_base::CitedText<fair_base::Cited> {
        match self {
            NumKind::Base(num) => {
                fair_base::CitedText::from(TypeRole::of_base(Base::Num(num)).word())
            }
            NumKind::Quantity(of) => fair_base::CitedText::new().cite(symbols.path(of.symbol())),
        }
    }

    /// Whether its values are whole.
    #[must_use]
    pub const fn whole(self) -> bool {
        match self {
            NumKind::Base(base) => base.whole(),
            NumKind::Quantity(_) => false,
        }
    }

    /// What `self + right` is.
    ///
    /// # Errors
    /// The sum gives nothing for the two kinds. The error says why.
    pub fn sum(self, right: NumKind) -> Result<NumKind, NoRule> {
        Operands(self, right).add()
    }

    /// What `self - right` is.
    ///
    /// # Errors
    /// The difference gives nothing for the two kinds. The error says why.
    pub fn difference(self, right: NumKind) -> Result<NumKind, NoRule> {
        Operands(self, right).sub()
    }

    /// What `self * right` is.
    ///
    /// # Errors
    /// The product gives nothing for the two kinds. The error says why.
    pub fn product(self, right: NumKind) -> Result<NumKind, NoRule> {
        Operands(self, right).mul()
    }

    /// What `self / right` is.
    ///
    /// # Errors
    /// The quotient gives nothing for the two kinds. The error says why.
    pub fn quotient(self, right: NumKind) -> Result<NumKind, NoRule> {
        Operands(self, right).div()
    }

    /// What `-self` is.
    ///
    /// # Errors
    /// A moment has no negative.
    pub const fn neg(self) -> Result<NumKind, NoRule> {
        match self {
            num!(Time) => Err(NoRule(unruled::NoRuleKind::Moment)),
            num!(Int | Ratio | Duration) | NumKind::Quantity(_) => Ok(self),
        }
    }

    /// The kind `<` and its kin compare `self` and `right` at: numbers
    /// of one kind, where an int is a ratio, quantities of one unit, two
    /// spans and two moments.
    ///
    /// # Errors
    /// The two kinds have no order between them.
    pub fn order(self, right: NumKind) -> Result<NumKind, NoRule> {
        use NumKind::Quantity;
        match (self, right) {
            (num!(Int), num!(Int)) => Ok(INT),
            (num!(Int | Ratio), num!(Int | Ratio)) => Ok(RATIO),
            (Quantity(a), Quantity(b)) => same(a, b, self),
            (num!(Duration), num!(Duration)) => Ok(DURATION),
            (num!(Time), num!(Time)) => Ok(TIME),
            (num!(Int | Ratio), Quantity(_) | num!(Duration | Time))
            | (Quantity(_), num!(Int | Ratio | Duration | Time))
            | (num!(Duration), num!(Int | Ratio | Time) | Quantity(_))
            | (num!(Time), num!(Int | Ratio | Duration) | Quantity(_)) => {
                Err(NoRule(unruled::NoRuleKind::Kinds))
            }
        }
    }
}

/// `gives`, where the two units are one.
fn same(a: UnitId, b: UnitId, gives: NumKind) -> Result<NumKind, NoRule> {
    if a == b {
        Ok(gives)
    } else {
        Err(NoRule(unruled::NoRuleKind::Units))
    }
}

/// The kinds of an operator of arithmetic's two operands, which each
/// operator reads the kind it gives from.
struct Operands(NumKind, NumKind);

impl Operands {
    /// What a sum or a difference gives: `span_then_moment` of a span and a
    /// moment after it, `two_moments` of two moments.
    fn sum(
        &self,
        span_then_moment: Result<NumKind, NoRule>,
        two_moments: Result<NumKind, NoRule>,
    ) -> Result<NumKind, NoRule> {
        use NumKind::Quantity;
        let Operands(left, right) = *self;
        match (left, right) {
            (num!(Int), num!(Int)) => Ok(INT),
            (num!(Int | Ratio), num!(Int | Ratio)) => Ok(RATIO),
            (Quantity(a), Quantity(b)) => same(a, b, left),
            (num!(Duration), num!(Duration)) => Ok(DURATION),
            (num!(Time), num!(Duration)) => Ok(TIME),
            (num!(Duration), num!(Time)) => span_then_moment,
            (num!(Time), num!(Time)) => two_moments,
            (num!(Int | Ratio), Quantity(_) | num!(Duration | Time))
            | (Quantity(_) | num!(Duration | Time), num!(Int | Ratio))
            | (Quantity(_), num!(Duration | Time))
            | (num!(Duration | Time), Quantity(_)) => Err(NoRule(unruled::NoRuleKind::Kinds)),
        }
    }
}

impl Operands {
    fn add(&self) -> Result<NumKind, NoRule> {
        self.sum(Ok(TIME), Err(NoRule(unruled::NoRuleKind::Moment)))
    }

    fn sub(&self) -> Result<NumKind, NoRule> {
        self.sum(Err(NoRule(unruled::NoRuleKind::Moment)), Ok(DURATION))
    }

    fn mul(&self) -> Result<NumKind, NoRule> {
        use NumKind::Quantity;
        let Operands(left, right) = *self;
        match (left, right) {
            (num!(Int), num!(Int)) => Ok(INT),
            (num!(Int | Ratio), num!(Int | Ratio)) => Ok(RATIO),
            (Quantity(_) | num!(Duration), num!(Int | Ratio)) => Ok(left),
            (num!(Int | Ratio), Quantity(_) | num!(Duration)) => Ok(right),
            (num!(Time), _) | (_, num!(Time)) => Err(NoRule(unruled::NoRuleKind::Moment)),
            (Quantity(_) | num!(Duration), Quantity(_) | num!(Duration)) => {
                Err(NoRule(unruled::NoRuleKind::Dimension))
            }
        }
    }

    fn div(&self) -> Result<NumKind, NoRule> {
        use NumKind::Quantity;
        let Operands(left, right) = *self;
        match (left, right) {
            (num!(Int | Ratio), num!(Int | Ratio)) | (num!(Duration), num!(Duration)) => Ok(RATIO),
            (Quantity(a), Quantity(b)) => same(a, b, RATIO),
            (Quantity(_) | num!(Duration), num!(Int | Ratio)) => Ok(left),
            (num!(Time), _) | (_, num!(Time)) => Err(NoRule(unruled::NoRuleKind::Moment)),
            (num!(Int | Ratio), Quantity(_) | num!(Duration)) => {
                Err(NoRule(unruled::NoRuleKind::Dimension))
            }
            (Quantity(_), num!(Duration)) | (num!(Duration), Quantity(_)) => {
                Err(NoRule(unruled::NoRuleKind::Kinds))
            }
        }
    }
}
