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
        todo!()
    }

    /// What each operand is where the whole is `holds`, where that settles both.
    #[must_use]
    pub(crate) const fn sides_when(self, holds: bool) -> Option<(bool, bool)> {
        todo!()
    }

    /// The truth of joining two known truths.
    #[must_use]
    pub const fn apply(self, left: bool, right: bool) -> bool {
        todo!()
    }

    /// The truth of the left operand under which the right decides the
    /// join, none where the right decides it whatever the left.
    #[must_use]
    pub const fn opens_right(self) -> Option<bool> {
        todo!()
    }

    /// What a known `left` operand settles the join to without reading `right`.
    #[must_use]
    pub const fn settled_left(self, left: bool) -> Option<bool> {
        todo!()
    }

    /// What a known `right` operand settles the join to even when `left` is unknown.
    #[must_use]
    pub const fn settled_right(self, right: bool) -> Option<bool> {
        todo!()
    }

    /// Where one side is `known` and did not settle the join, whether the
    /// remaining side is negated (`false ⇔ p` and `p ⇒ false` become `¬p`).
    #[must_use]
    pub const fn negates_rest(self, known: bool) -> bool {
        todo!()
    }

    fn spelling(self) -> &'static str {
        todo!()
    }
}

impl std::fmt::Display for Logic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }

    /// The same order with its sides swapped: `>` for `<`.
    #[must_use]
    pub const fn flipped(self) -> Ordered {
        todo!()
    }

    /// Whether the sides may not be equal: `<` and `>`.
    #[must_use]
    pub const fn strict(self) -> bool {
        todo!()
    }

    fn spelling(self) -> &'static str {
        todo!()
    }
}

impl std::fmt::Display for Ordered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }

    /// The law trigger head of `*` or `/`, none for `+` and `-`.
    #[must_use]
    pub(crate) const fn law_head(self) -> Option<LawHead> {
        todo!()
    }

    /// Combines number kinds `left` and `right` under this operator.
    ///
    /// # Errors
    /// The two number kinds have no rule for this operator.
    pub fn rule(self, left: NumKind, right: NumKind) -> Result<ArithRule, NoRule> {
        todo!()
    }

    fn spelling(self) -> &'static str {
        todo!()
    }
}

impl std::fmt::Display for Arith {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }
}

impl std::fmt::Display for SetMade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }
}

impl std::fmt::Display for Modal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }
}

impl std::fmt::Display for Timed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }
}

impl<V: Version> std::fmt::Display for TemporalOp<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }

    /// Whether it is `min` or `max`.
    #[must_use]
    pub const fn is_extremum(self) -> bool {
        todo!()
    }

    fn spelling(self) -> &'static str {
        todo!()
    }
}

impl std::fmt::Display for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}
