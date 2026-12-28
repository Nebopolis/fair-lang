//! Core operators stored on terms, so no reader past elaboration names a
//! syntax operator. Each spells itself through syntax's one table of marks
//! and keywords.

use fair_base::Parts;
use fair_lang_base::{Diagnosed, Leaf, MapParts};
use fair_syntax::{Kw, Punct, Spelling as _};
use fair_types::num::{NoRule, NumKind};

use crate::forms::{ArithRule, Version};
use crate::handles::LawHead;

/// An operator of logic between two truths.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Logic {
    /// `∧`.
    And,
    /// `∨`.
    Or,
    /// `⇒`.
    Implies,
    /// `⇔`.
    Iff,
}

impl Logic {
    /// What the right operand may take of the left: that it holds (`∧`, `⇒`),
    /// that it fails (`∨`), or nothing (`⇔`). Where it holds, the right reads
    /// what an `is` on the left binds.
    #[must_use]
    pub const fn left_known(self) -> Option<bool> {
        match self {
            Logic::And | Logic::Implies => Some(true),
            Logic::Or => Some(false),
            Logic::Iff => None,
        }
    }

    /// What each operand is where the whole is `holds`, where that settles both.
    #[must_use]
    pub(crate) const fn sides_when(self, holds: bool) -> Option<(bool, bool)> {
        match (self, holds) {
            (Logic::And, true) => Some((true, true)),
            (Logic::Or, false) => Some((false, false)),
            (Logic::Implies, false) => Some((true, false)),
            (Logic::And | Logic::Implies | Logic::Iff, _) | (Logic::Or, true) => None,
        }
    }

    /// The truth of joining two known truths.
    #[must_use]
    pub const fn apply(self, left: bool, right: bool) -> bool {
        match self {
            Logic::And => left && right,
            Logic::Or => left || right,
            Logic::Implies => !left || right,
            Logic::Iff => left == right,
        }
    }

    /// The truth of the left operand under which the right decides the
    /// join, none where the right decides it whatever the left.
    #[must_use]
    pub const fn opens_right(self) -> Option<bool> {
        match (self.settled_left(true), self.settled_left(false)) {
            (None, Some(_)) => Some(true),
            (Some(_), None) => Some(false),
            (None, None) | (Some(_), Some(_)) => None,
        }
    }

    /// What a known `left` operand settles the join to without reading `right`.
    #[must_use]
    pub const fn settled_left(self, left: bool) -> Option<bool> {
        match (self, left) {
            (Logic::And, false) => Some(false),
            (Logic::Or, true) | (Logic::Implies, false) => Some(true),
            (Logic::And | Logic::Or | Logic::Implies | Logic::Iff, _) => None,
        }
    }

    /// What a known `right` operand settles the join to even when `left` is unknown.
    #[must_use]
    pub const fn settled_right(self, right: bool) -> Option<bool> {
        let by_right = match self {
            Logic::Implies => Logic::Or,
            Logic::And | Logic::Or | Logic::Iff => self,
        };
        by_right.settled_left(right)
    }

    /// Where one side is `known` and did not settle the join, whether the
    /// remaining side is negated (`false ⇔ p` and `p ⇒ false` become `¬p`).
    #[must_use]
    pub const fn negates_rest(self, known: bool) -> bool {
        match self {
            Logic::And | Logic::Or => false,
            Logic::Iff | Logic::Implies => !known,
        }
    }

    fn spelling(self) -> &'static str {
        match self {
            Logic::And => Punct::And,
            Logic::Or => Punct::Or,
            Logic::Implies => Punct::Implies,
            Logic::Iff => Punct::Iff,
        }
        .spelling()
    }
}

impl std::fmt::Display for Logic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// An order between two numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Ordered {
    /// `<`.
    Less,
    /// `≤`.
    AtMost,
    /// `>`.
    Greater,
    /// `≥`.
    AtLeast,
}

impl Ordered {
    /// The two sides least first: as written for `<` and `≤`, swapped for `>`
    /// and `≥`.
    #[must_use]
    pub fn ordered<T>(self, left: T, right: T) -> (T, T) {
        match self {
            Ordered::Less | Ordered::AtMost => (left, right),
            Ordered::Greater | Ordered::AtLeast => (right, left),
        }
    }

    /// The same order with its sides swapped: `>` for `<`.
    #[must_use]
    pub const fn flipped(self) -> Ordered {
        match self {
            Ordered::Less => Ordered::Greater,
            Ordered::AtMost => Ordered::AtLeast,
            Ordered::Greater => Ordered::Less,
            Ordered::AtLeast => Ordered::AtMost,
        }
    }

    /// Whether the sides may not be equal: `<` and `>`.
    #[must_use]
    pub const fn strict(self) -> bool {
        match self {
            Ordered::Less | Ordered::Greater => true,
            Ordered::AtMost | Ordered::AtLeast => false,
        }
    }

    fn spelling(self) -> &'static str {
        match self {
            Ordered::Less => Punct::Lt,
            Ordered::AtMost => Punct::Le,
            Ordered::Greater => Punct::Gt,
            Ordered::AtLeast => Punct::Ge,
        }
        .spelling()
    }
}

impl std::fmt::Display for Ordered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// An operator of arithmetic between two numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Arith {
    /// `+`.
    Add,
    /// `-`.
    Sub,
    /// `×`.
    Mul,
    /// `/`, which divides exactly.
    Div,
}

impl Arith {
    /// Whether it is `/`.
    #[must_use]
    pub const fn is_div(self) -> bool {
        matches!(self, Arith::Div)
    }

    /// The law trigger head of `*` or `/`, none for `+` and `-`.
    #[must_use]
    pub(crate) const fn law_head(self) -> Option<LawHead> {
        match self {
            Arith::Mul => Some(LawHead::Product),
            Arith::Div => Some(LawHead::Quotient),
            Arith::Add | Arith::Sub => None,
        }
    }

    /// Combines number kinds `left` and `right` under this operator.
    ///
    /// # Errors
    /// The two number kinds have no rule for this operator.
    pub fn rule(self, left: NumKind, right: NumKind) -> Result<ArithRule, NoRule> {
        let gives = match self {
            Arith::Add => left.sum(right),
            Arith::Sub => left.difference(right),
            Arith::Mul => left.product(right),
            Arith::Div => left.quotient(right),
        }?;
        Ok(ArithRule { left, right, gives })
    }

    fn spelling(self) -> &'static str {
        match self {
            Arith::Add => Punct::Plus,
            Arith::Sub => Punct::Minus,
            Arith::Mul => Punct::Times,
            Arith::Div => Punct::Div,
        }
        .spelling()
    }
}

impl std::fmt::Display for Arith {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// An operator between two sets of one type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum SetMade {
    /// `∪`.
    Union,
    /// `∩`.
    Inter,
    /// `∖`.
    Without,
}

impl SetMade {
    fn spelling(self) -> &'static str {
        match self {
            SetMade::Union => Punct::Union,
            SetMade::Inter => Punct::Inter,
            SetMade::Without => Punct::Without,
        }
        .spelling()
    }
}

impl std::fmt::Display for SetMade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// A modal operator over the states of a run, before its one operand.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Modal {
    /// `□ P`: in every state.
    Always,
    /// `◇ P`: in some later state.
    Eventually,
    /// `once P`: in some earlier state.
    Once,
}

impl Modal {
    fn spelling(self) -> &'static str {
        match self {
            Modal::Always => Punct::Always.spelling(),
            Modal::Eventually => Punct::Eventually.spelling(),
            Modal::Once => Kw::Once.spelling(),
        }
    }
}

impl std::fmt::Display for Modal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// An order in time between two truths.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Timed {
    /// `P before Q`.
    Before,
    /// `P until Q`.
    Until,
}

impl Timed {
    fn spelling(self) -> &'static str {
        match self {
            Timed::Before => Kw::Before,
            Timed::Until => Kw::Until,
        }
        .spelling()
    }
}

impl std::fmt::Display for Timed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// An operator over the states of a run, carrying its operand terms.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum TemporalOp<V: Version> {
    /// One before its one operand: `□`, `◇`, `once`.
    Modal(Modal, V::Term),
    /// One between two: `before`, `until`.
    Time(Timed, V::Term, V::Term),
    /// `◇≤ d · P`: the duration first, then what holds within it.
    Within {
        /// Maximum elapsed duration.
        bound: V::Term,
        /// Condition that holds within `bound`.
        target: V::Term,
    },
}

impl<V: Version> TemporalOp<V> {
    fn spelling(&self) -> &'static str {
        match self {
            TemporalOp::Modal(op, _) => op.spelling(),
            TemporalOp::Time(op, ..) => op.spelling(),
            TemporalOp::Within { .. } => Punct::Within.spelling(),
        }
    }
}

impl<V: Version> std::fmt::Display for TemporalOp<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

/// What a binder says of the members it ranges over.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Binding {
    /// `∀`: the body holds of every member.
    Every,
    /// `∃`: the body holds of some member.
    Some,
    /// `count`: how many the body holds of.
    Count,
    /// `sum`: the total of the body's numbers.
    Sum,
    /// `each`: the set of the body's values.
    Each,
    /// `min`: the least.
    Least,
    /// `max`: the greatest.
    Greatest,
}

impl Binding {
    /// Whether it is `max`.
    #[must_use]
    pub const fn is_greatest(self) -> bool {
        matches!(self, Binding::Greatest)
    }

    /// Whether it is `min` or `max`.
    #[must_use]
    pub const fn is_extremum(self) -> bool {
        matches!(self, Binding::Least | Binding::Greatest)
    }

    fn spelling(self) -> &'static str {
        match self {
            Binding::Every => Punct::Forall.spelling(),
            Binding::Some => Punct::Exists.spelling(),
            Binding::Count => Kw::Count.spelling(),
            Binding::Sum => Kw::Sum.spelling(),
            Binding::Each => Kw::Each.spelling(),
            Binding::Least => Kw::Min.spelling(),
            Binding::Greatest => Kw::Max.spelling(),
        }
    }
}

/// What a binder with keys gives of the members, which its keys order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum Keyed {
    /// `min`: the first of them.
    Least,
    /// `max`: the last of them.
    Greatest,
    /// `each`: the list of them all, in their order.
    Each,
}

impl Keyed {
    /// The quantifier it is written with.
    #[must_use]
    pub const fn quant(self) -> Binding {
        match self {
            Keyed::Least => Binding::Least,
            Keyed::Greatest => Binding::Greatest,
            Keyed::Each => Binding::Each,
        }
    }
}

impl std::fmt::Display for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}
